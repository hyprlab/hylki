//! The card's ray tracing units. OpenGL has no way to them, so they are asked
//! through Vulkan, on the same card, and what both work on is kept in memory
//! that the two share: pictures that OpenGL draws and Vulkan reads, or the
//! other way round, and signals that say when one is through with them.

use std::ffi::CStr;
use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};
use std::sync::OnceLock;

use ash::{khr, vk};
use glow::HasContext;

use super::super::super::gl::{Gl, Picture};

const NEEDED: [&CStr; 5] = [
    khr::acceleration_structure::NAME,
    khr::ray_query::NAME,
    khr::deferred_host_operations::NAME,
    khr::external_memory_fd::NAME,
    khr::external_semaphore_fd::NAME,
];

// What OpenGL calls the things that are shared.
const DEVICE_UUID: u32 = 0x9597;
const DRIVER_UUID: u32 = 0x9598;
const DEDICATED: u32 = 0x9581;
const OPAQUE_FD: u32 = 0x9586;
const LAYOUT_GENERAL: u32 = 0x958D;

/// Which card it is, and which driver.
pub(in super::super) type Ids = [[u8; 16]; 2];

/// The calls glow does not know.
#[derive(Clone, Copy)]
pub(in super::super) struct Shares {
    make_memory: unsafe extern "C" fn(i32, *mut u32),
    drop_memory: unsafe extern "C" fn(i32, *const u32),
    tell_memory: unsafe extern "C" fn(u32, u32, *const i32),
    import_memory: unsafe extern "C" fn(u32, u64, u32, i32),
    keep_picture: unsafe extern "C" fn(u32, i32, u32, i32, i32, u32, u64),
    make_signal: unsafe extern "C" fn(i32, *mut u32),
    drop_signal: unsafe extern "C" fn(i32, *const u32),
    import_signal: unsafe extern "C" fn(u32, u32, i32),
    signal: unsafe extern "C" fn(u32, u32, *const u32, u32, *const u32, *const u32),
    wait: unsafe extern "C" fn(u32, u32, *const u32, u32, *const u32, *const u32),
}

impl Shares {
    /// And which card and which driver OpenGL runs on.
    pub(super) fn of(gl: &Gl) -> Result<(Self, Ids), String> {
        let known = gl.raw.supported_extensions();
        for name in ["GL_EXT_memory_object_fd", "GL_EXT_semaphore_fd"] {
            if !known.contains(name) {
                return Err(format!("no {name}"));
            }
        }
        // SAFETY: each has the signature its extension gives it, and both of
        // those are there. An id is 16 bytes long.
        unsafe {
            macro_rules! get {
                ($name:literal) => {
                    std::mem::transmute(gl.function($name).ok_or_else(|| format!("no {:?}", $name))?)
                };
            }
            let id: unsafe extern "C" fn(u32, u32, *mut u8) = get!(c"glGetUnsignedBytei_vEXT");
            let driver: unsafe extern "C" fn(u32, *mut u8) = get!(c"glGetUnsignedBytevEXT");
            let mut ids = [[0; 16]; 2];
            id(DEVICE_UUID, 0, ids[0].as_mut_ptr());
            driver(DRIVER_UUID, ids[1].as_mut_ptr());
            let shares = Self {
                make_memory: get!(c"glCreateMemoryObjectsEXT"),
                drop_memory: get!(c"glDeleteMemoryObjectsEXT"),
                tell_memory: get!(c"glMemoryObjectParameterivEXT"),
                import_memory: get!(c"glImportMemoryFdEXT"),
                keep_picture: get!(c"glTexStorageMem2DEXT"),
                make_signal: get!(c"glGenSemaphoresEXT"),
                drop_signal: get!(c"glDeleteSemaphoresEXT"),
                import_signal: get!(c"glImportSemaphoreFdEXT"),
                signal: get!(c"glSignalSemaphoreEXT"),
                wait: get!(c"glWaitSemaphoreEXT"),
            };
            Ok((shares, ids))
        }
    }
}

/// Memory on the card and the numbers in it.
pub(super) struct Buffer {
    pub(super) id: vk::Buffer,
    memory: vk::DeviceMemory,
    pub(super) address: u64,
    /// Where the processor writes to it, if it may.
    pub(super) here: *mut u8,
    pub(super) size: u64,
}

// SAFETY: `here` is where the memory is in this process, whichever thread
// writes to it, and only the one that owns the buffer does.
unsafe impl Send for Buffer {}

/// A picture of both.
pub(super) struct Shared {
    pub(super) image: vk::Image,
    pub(super) view: vk::ImageView,
    memory: vk::DeviceMemory,
    object: u32,
    pub(super) picture: Picture,
}

/// Something one says to the other.
pub(super) struct Signal {
    pub(super) id: vk::Semaphore,
    object: u32,
}

pub(super) struct Card {
    _entry: ash::Entry,
    instance: ash::Instance,
    pub(super) device: ash::Device,
    pub(super) builds: khr::acceleration_structure::Device,
    memory_fd: khr::external_memory_fd::Device,
    signal_fd: khr::external_semaphore_fd::Device,
    pub(super) queue: vk::Queue,
    pub(super) family: u32,
    memories: vk::PhysicalDeviceMemoryProperties,
    /// What a place to build in has to be a multiple of.
    pub(super) grain: u64,
    shares: Shares,
}

fn said(e: vk::Result) -> String {
    format!("Vulkan: {e}")
}

/// The cards there are that trace rays, with their ids and their drivers'.
/// Whatever keeps one from being asked means there is none.
unsafe fn cards(instance: &ash::Instance) -> Vec<(vk::PhysicalDevice, Ids)> {
    let mut found = Vec::new();
    for card in instance.enumerate_physical_devices().unwrap_or_default() {
        let mut ids = vk::PhysicalDeviceIDProperties::default();
        let mut about = vk::PhysicalDeviceProperties2::default().push_next(&mut ids);
        instance.get_physical_device_properties2(card, &mut about);
        let about = about.properties;
        // The processor can do it too, but nobody would wait for that.
        if about.api_version < vk::API_VERSION_1_2 || about.device_type == vk::PhysicalDeviceType::CPU {
            continue;
        }
        let has = instance.enumerate_device_extension_properties(card).unwrap_or_default();
        if !NEEDED.iter().all(|name| has.iter().any(|e| e.extension_name_as_c_str() == Ok(name))) {
            continue;
        }
        let mut query = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
        let mut builds = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
        let mut can = vk::PhysicalDeviceFeatures2::default().push_next(&mut query).push_next(&mut builds);
        instance.get_physical_device_features2(card, &mut can);
        if query.ray_query == vk::TRUE && builds.acceleration_structure == vk::TRUE {
            found.push((card, [ids.device_uuid, ids.driver_uuid]));
        }
    }
    found
}

unsafe fn vulkan() -> Result<(ash::Entry, ash::Instance), String> {
    let entry = ash::Entry::load().map_err(|e| e.to_string())?;
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
    let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).map_err(said)?;
    Ok((entry, instance))
}

/// Done on a thread of its own. Vulkan asks every driver installed whether it
/// has a card, and NVIDIA's lets go of the OpenGL context of the thread it is
/// asked on, card or none.
fn aside<T: Send>(job: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| s.spawn(job).join().expect("Vulkan's thread"))
}

/// Whether some card here can trace rays. Takes a moment the first time.
pub(in crate::ui) fn able() -> bool {
    static ABLE: OnceLock<bool> = OnceLock::new();
    *ABLE.get_or_init(|| {
        aside(|| {
            // SAFETY: the instance is not used past its end, and nothing made
            // of it outlives it.
            unsafe {
                vulkan().is_ok_and(|(_entry, instance)| {
                    let any = !cards(&instance).is_empty();
                    instance.destroy_instance(None);
                    any
                })
            }
        })
    })
}

impl Card {
    /// The card OpenGL draws on, if that traces rays. No context is needed for
    /// it, nor for buffers.
    pub(super) fn new((shares, ids): (Shares, Ids)) -> Result<Self, String> {
        // SAFETY: plain calls in the order Vulkan wants them; all that is
        // handed over lives until the call is done.
        unsafe {
            let (entry, instance, (device, card, family)) = aside(|| {
                let (entry, instance) = vulkan()?;
                match Self::on(&instance, ids) {
                    Ok(found) => Ok((entry, instance, found)),
                    Err(e) => {
                        instance.destroy_instance(None);
                        Err(e)
                    }
                }
            })?;
            let mut about = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
            instance.get_physical_device_properties2(card, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut about));
            Ok(Self {
                builds: khr::acceleration_structure::Device::new(&instance, &device),
                memory_fd: khr::external_memory_fd::Device::new(&instance, &device),
                signal_fd: khr::external_semaphore_fd::Device::new(&instance, &device),
                queue: device.get_device_queue(family, 0),
                family,
                memories: instance.get_physical_device_memory_properties(card),
                grain: u64::from(about.min_acceleration_structure_scratch_offset_alignment).max(1),
                shares,
                device,
                instance,
                _entry: entry,
            })
        }
    }

    unsafe fn on(instance: &ash::Instance, ids: Ids) -> Result<(ash::Device, vk::PhysicalDevice, u32), String> {
        let (card, _) = cards(instance).into_iter().find(|(_, its)| *its == ids).ok_or("this card does not trace rays")?;
        let families = instance.get_physical_device_queue_family_properties(card);
        // One made for this alone does not hold up the desktop's drawing.
        let computes = |f: &vk::QueueFamilyProperties| f.queue_flags.contains(vk::QueueFlags::COMPUTE);
        let family = families
            .iter()
            .position(|f| computes(f) && !f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .or_else(|| families.iter().position(computes))
            .ok_or("no queue to compute on")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        let names = NEEDED.map(CStr::as_ptr);
        let mut query = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut builds = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default().acceleration_structure(true);
        let mut more = vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(true);
        let info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&names)
            .push_next(&mut query)
            .push_next(&mut builds)
            .push_next(&mut more);
        let device = instance.create_device(card, &info, None).map_err(said)?;
        Ok((device, card, family))
    }

    fn memory_for(&self, needs: vk::MemoryRequirements, want: vk::MemoryPropertyFlags) -> Result<u32, String> {
        (0..self.memories.memory_type_count)
            .find(|i| needs.memory_type_bits & (1 << i) != 0 && self.memories.memory_types[*i as usize].property_flags.contains(want))
            .ok_or_else(|| "no memory of that kind".into())
    }

    /// Room for `size` bytes, which the processor writes to if `here`.
    pub(super) fn buffer(&self, size: u64, usage: vk::BufferUsageFlags, here: bool) -> Result<Buffer, String> {
        let size = size.max(16);
        // SAFETY: the buffer is bound to memory made to its needs, and that
        // is mapped only if it can be.
        unsafe {
            let usage = usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
            let id = self.device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None).map_err(said)?;
            let needs = self.device.get_buffer_memory_requirements(id);
            let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
            let kind = if here { self.memory_for(needs, host | local).or_else(|_| self.memory_for(needs, host))? } else { self.memory_for(needs, local)? };
            let mut flags = vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            let info = vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(kind).push_next(&mut flags);
            let memory = self.device.allocate_memory(&info, None).map_err(said)?;
            self.device.bind_buffer_memory(id, memory, 0).map_err(said)?;
            let at = if here { self.device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).map_err(said)?.cast() } else { std::ptr::null_mut() };
            let address = self.device.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(id));
            Ok(Buffer { id, memory, address, here: at, size })
        }
    }

    pub(super) fn drop_buffer(&self, buffer: Buffer) {
        // SAFETY: nothing on the card reads it any more, which is the
        // caller's to see to.
        unsafe {
            self.device.destroy_buffer(buffer.id, None);
            self.device.free_memory(buffer.memory, None);
        }
    }

    /// A picture that OpenGL and Vulkan both have. `deep` keeps whole floats
    /// instead of halves.
    pub(super) fn share(&self, gl: &Gl, (w, h): (i32, i32), deep: bool) -> Result<Shared, String> {
        let (format, inner) = if deep { (vk::Format::R32G32B32A32_SFLOAT, glow::RGBA32F) } else { (vk::Format::R16G16B16A16_SFLOAT, glow::RGBA16F) };
        let kind = vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD;
        // SAFETY: the memory has its image alone in it, and what OpenGL is
        // told of the picture is what Vulkan made. The handle is OpenGL's
        // once it has been imported.
        unsafe {
            let mut outside = vk::ExternalMemoryImageCreateInfo::default().handle_types(kind);
            let usage = vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D { width: w as u32, height: h as u32, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage)
                .push_next(&mut outside);
            let image = self.device.create_image(&info, None).map_err(said)?;
            let needs = self.device.get_image_memory_requirements(image);
            let mut out = vk::ExportMemoryAllocateInfo::default().handle_types(kind);
            let mut alone = vk::MemoryDedicatedAllocateInfo::default().image(image);
            let info = vk::MemoryAllocateInfo::default()
                .allocation_size(needs.size)
                .memory_type_index(self.memory_for(needs, vk::MemoryPropertyFlags::DEVICE_LOCAL)?)
                .push_next(&mut out)
                .push_next(&mut alone);
            let memory = self.device.allocate_memory(&info, None).map_err(said)?;
            self.device.bind_image_memory(image, memory, 0).map_err(said)?;
            let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
            let view = self
                .device
                .create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range), None)
                .map_err(said)?;
            let fd = self.memory_fd.get_memory_fd(&vk::MemoryGetFdInfoKHR::default().memory(memory).handle_type(kind)).map_err(said)?;
            let fd = OwnedFd::from_raw_fd(fd);
            let mut object = 0;
            (self.shares.make_memory)(1, &mut object);
            (self.shares.tell_memory)(object, DEDICATED, &1);
            (self.shares.import_memory)(object, needs.size, OPAQUE_FD, fd.into_raw_fd());
            let id = gl.raw.create_texture()?;
            gl.raw.bind_texture(glow::TEXTURE_2D, Some(id));
            (self.shares.keep_picture)(glow::TEXTURE_2D, 1, inner, w, h, object, 0);
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
                (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.raw.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            let shared = Shared { image, view, memory, object, picture: Picture { id, width: w, height: h } };
            match gl.raw.get_error() {
                glow::NO_ERROR => Ok(shared),
                e => {
                    self.drop_shared(gl, shared);
                    Err(format!("OpenGL does not take the picture ({e:#x})"))
                }
            }
        }
    }

    pub(super) fn drop_shared(&self, gl: &Gl, shared: Shared) {
        gl.drop_picture(shared.picture);
        // SAFETY: neither side uses it any more, which is the caller's to
        // see to.
        unsafe {
            (self.shares.drop_memory)(1, &shared.object);
            self.device.destroy_image_view(shared.view, None);
            self.device.destroy_image(shared.image, None);
            self.device.free_memory(shared.memory, None);
        }
    }

    pub(super) fn signal(&self) -> Result<Signal, String> {
        let kind = vk::ExternalSemaphoreHandleTypeFlags::OPAQUE_FD;
        // SAFETY: as with the pictures.
        unsafe {
            let mut out = vk::ExportSemaphoreCreateInfo::default().handle_types(kind);
            let id = self.device.create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut out), None).map_err(said)?;
            let fd = self.signal_fd.get_semaphore_fd(&vk::SemaphoreGetFdInfoKHR::default().semaphore(id).handle_type(kind)).map_err(said)?;
            let mut object = 0;
            (self.shares.make_signal)(1, &mut object);
            (self.shares.import_signal)(object, OPAQUE_FD, OwnedFd::from_raw_fd(fd).into_raw_fd());
            Ok(Signal { id, object })
        }
    }

    pub(super) fn drop_signal(&self, signal: Signal) {
        // SAFETY: as above.
        unsafe {
            (self.shares.drop_signal)(1, &signal.object);
            self.device.destroy_semaphore(signal.id, None);
        }
    }

    /// OpenGL is through with `pictures`, once it gets there.
    pub(super) fn give(&self, gl: &Gl, signal: &Signal, pictures: &[&Shared]) {
        let (ids, layouts) = named(pictures);
        // SAFETY: as many names as layouts. Vulkan may only wait for what is
        // on its way, so this is sent off.
        unsafe {
            (self.shares.signal)(signal.object, 0, std::ptr::null(), ids.len() as u32, ids.as_ptr(), layouts.as_ptr());
            gl.raw.flush();
        }
    }

    /// OpenGL waits for Vulkan before it goes on with `pictures`.
    pub(super) fn take(&self, signal: &Signal, pictures: &[&Shared]) {
        let (ids, layouts) = named(pictures);
        // SAFETY: as above, and the signal has been submitted.
        unsafe { (self.shares.wait)(signal.object, 0, std::ptr::null(), ids.len() as u32, ids.as_ptr(), layouts.as_ptr()) };
    }

    /// Everything made of this is gone before it.
    pub(super) fn close(self) {
        // SAFETY: that is the caller's to see to.
        aside(|| unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        });
    }
}

fn named(pictures: &[&Shared]) -> (Vec<u32>, Vec<u32>) {
    pictures.iter().map(|p| (p.picture.id.0.get(), LAYOUT_GENERAL)).unzip()
}

impl Buffer {
    /// Put `values` at `offset` bytes from its start.
    pub(super) fn write<T: Copy>(&self, offset: u64, values: &[T]) {
        let bytes = std::mem::size_of_val(values);
        assert!(!self.here.is_null() && offset + bytes as u64 <= self.size);
        // SAFETY: it is mapped and there is room, as was just made sure of.
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr().cast::<u8>(), self.here.add(offset as usize), bytes) };
    }
}
