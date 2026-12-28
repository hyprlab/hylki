//! Light by ray tracing: the reef as the card's own tracing units take it,
//! and the program that follows light through that for every point of the
//! picture.

use ash::vk;

use super::super::super::gl::Gl;
use super::super::shape::{Shape, POINT, V3};
use super::card::{Buffer, Card, Ids, Shared, Shares, Signal};

/// How a shape is colored: as what lives does, by its hue; as sand; or as
/// this one of the animals.
pub(in super::super) const LIVES: u32 = 0;
pub(in super::super) const SAND: u32 = 31;
pub(in super::super) const BEAST: u32 = 32;

/// How many colors and animals the shader has room for.
pub(in super::super) const HUES: usize = 16;
pub(in super::super) const BEASTLY: usize = 32;

/// Where something stands: three rows, each a turn and a place.
pub(in super::super) type Stands = [f32; 12];

/// A shape in a place, and which of its colors it has.
pub(in super::super) struct Thing {
    pub(in super::super) shape: usize,
    pub(in super::super) hue: u32,
    pub(in super::super) stands: Stands,
}

/// What the shader is told of a picture, as it lays that out.
#[repr(C)]
#[derive(Clone, Copy)]
pub(in super::super) struct Scene {
    pub(in super::super) eye: [f32; 4],
    /// The picture's size, its number, and how many rays a point gets.
    pub(in super::super) size: [i32; 4],
    pub(in super::super) living: [[f32; 4]; 3 * HUES],
    pub(in super::super) beasts: [[f32; 4]; BEASTLY],
}

/// The program that follows the rays of a scene, and what it is given.
pub(in super::super) struct Follows {
    /// Compiled, from tools/gen-holo-rays.py.
    pub(in super::super) code: &'static [u8],
    /// How many bytes it is told of each picture.
    pub(in super::super) told: usize,
    /// How the four numbers of a point fit in a byte each.
    pub(in super::super) tint: fn([f32; 4]) -> [f32; 4],
    /// A list of its own that never changes.
    pub(in super::super) list: Vec<u32>,
}

/// One tree of boxes to trace through, and where it is kept.
struct Tree {
    id: vk::AccelerationStructureKHR,
    held: Buffer,
    address: u64,
}

/// What one picture needs on its way, while the next is begun.
struct Turn {
    commands: vk::CommandBuffer,
    done: vk::Fence,
    things: Buffer,
    scene: Buffer,
    set: vk::DescriptorSet,
}

/// The pictures the two hand each other.
pub(in super::super) struct Sheets {
    /// Where each point is and what sort of thing, and how it moves and faces.
    pub(super) place: Shared,
    pub(super) faces: Shared,
    /// What comes back: the sun and what is mirrored, and the light from
    /// all around.
    pub(super) sun: Shared,
    pub(super) light: Shared,
}

impl Sheets {
    fn all(&self) -> [&Shared; 4] {
        [&self.place, &self.faces, &self.sun, &self.light]
    }
}

pub(in super::super) struct Rays {
    card: Card,
    pool: vk::CommandPool,
    shapes: Vec<Tree>,
    top: Tree,
    /// Where the card works while it builds that.
    bench: Buffer,
    points: Buffer,
    order: Buffer,
    kinds: Buffer,
    list: Buffer,
    layout: vk::DescriptorSetLayout,
    pipes: vk::PipelineLayout,
    trace: vk::Pipeline,
    sets: vk::DescriptorPool,
    turns: [Turn; 2],
    turn: usize,
    /// That OpenGL is through with the pictures, and that Vulkan is. Made once
    /// there is a context at hand.
    signals: Option<[Signal; 2]>,
    /// How many things there are room for, and how many of them never move.
    room: usize,
    still: usize,
    pub(super) sheets: Option<Sheets>,
}

fn said(e: vk::Result) -> String {
    format!("Vulkan: {e}")
}

/// A direction in four bytes.
fn folded(n: V3) -> u32 {
    let sum = n.iter().map(|c| c.abs()).sum::<f32>().max(1e-9);
    let (mut x, mut y) = (n[0] / sum, n[1] / sum);
    if n[2] < 0.0 {
        let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
        (x, y) = ((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y));
    }
    let short = |v: f32| u32::from((v.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
    short(x) | short(y) << 16
}

fn bytes4(v: [f32; 4]) -> u32 {
    v.iter().rev().fold(0, |sum, c| sum << 8 | (c.clamp(0.0, 1.0) * 255.0).round() as u32)
}

fn words(code: &[u8]) -> Vec<u32> {
    code.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect()
}

/// Those of the reef.
pub(super) fn compiled() -> &'static [u8] {
    include_bytes!("rays.spv")
}

/// Up to this many triangles are built at a time: a card that is kept busy
/// for long holds up the whole desktop.
const AT_ONCE: usize = 1_500_000;

impl Rays {
    /// `shapes` with what each is colored like, those `things` that never
    /// move, and room for `more` that do, for the program `how`. This takes a
    /// good part of a second, and can be done on any thread.
    pub(in super::super) fn new(on: (Shares, Ids), shapes: &[(&Shape, u32)], things: &[Thing], more: usize, how: &Follows) -> Result<Self, String> {
        let card = Card::new(on)?;
        let nothing = nothing();
        let shapes: Vec<_> = shapes.iter().map(|(s, how)| (if s.order.is_empty() { &nothing } else { *s }, *how)).collect();
        let shapes = &shapes[..];
        // SAFETY: plain calls on a device this owns, each with what the
        // specification wants of it.
        unsafe {
            let d = &card.device;
            let pool = d
                .create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(card.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None)
                .map_err(said)?;
            let (points, order, kinds) = tables(&card, shapes, how.tint)?;
            let list = card.buffer(4 * how.list.len().max(1) as u64, vk::BufferUsageFlags::STORAGE_BUFFER, true)?;
            list.write(0, &how.list);
            let trees = grow(&card, pool, shapes)?;
            let room = things.len() + more;
            let (top, bench) = crown(&card, room)?;

            let storage = |at: u32| vk::DescriptorSetLayoutBinding::default().binding(at).descriptor_type(vk::DescriptorType::STORAGE_BUFFER);
            let image = |at: u32| vk::DescriptorSetLayoutBinding::default().binding(at).descriptor_type(vk::DescriptorType::STORAGE_IMAGE);
            let bindings = [
                vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR),
                storage(1),
                storage(2),
                storage(3),
                image(4),
                image(5),
                image(6),
                image(7),
                vk::DescriptorSetLayoutBinding::default().binding(8).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER),
                storage(9),
            ]
            .map(|b| b.descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE));
            let layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None).map_err(said)?;
            let layouts = [layout, layout];
            let pipes = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts[..1]), None).map_err(said)?;
            let code = words(how.code);
            let module = d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None).map_err(said)?;
            let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
            let made = d.create_compute_pipelines(vk::PipelineCache::null(), &[vk::ComputePipelineCreateInfo::default().stage(stage).layout(pipes)], None);
            d.destroy_shader_module(module, None);
            let trace = made.map_err(|(_, e)| said(e))?[0];

            let size = |ty, n| vk::DescriptorPoolSize { ty, descriptor_count: n };
            let sizes = [
                size(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR, 2),
                size(vk::DescriptorType::STORAGE_BUFFER, 8),
                size(vk::DescriptorType::STORAGE_IMAGE, 8),
                size(vk::DescriptorType::UNIFORM_BUFFER, 2),
            ];
            let sets = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(2).pool_sizes(&sizes), None).map_err(said)?;
            let both = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(sets).set_layouts(&layouts)).map_err(said)?;
            let commands = d
                .allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(2))
                .map_err(said)?;
            let turn = |n: usize| -> Result<Turn, String> {
                let input = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
                let all = card.buffer((room * size_of::<vk::AccelerationStructureInstanceKHR>()) as u64, input, true)?;
                let list: Vec<_> = things.iter().map(|t| placed(&trees, t, 0xFF)).collect();
                all.write(0, &list);
                Ok(Turn {
                    commands: commands[n],
                    done: card.device.create_fence(&vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED), None).map_err(said)?,
                    things: all,
                    scene: card.buffer(how.told as u64, vk::BufferUsageFlags::UNIFORM_BUFFER, true)?,
                    set: both[n],
                })
            };
            let turns = [turn(0)?, turn(1)?];
            let rays = Self { card, pool, shapes: trees, top, bench, points, order, kinds, list, layout, pipes, trace, sets, turns, turn: 0, signals: None, room, still: things.len(), sheets: None };
            rays.bind_tables();
            Ok(rays)
        }
    }

    /// Tell the program where its lists are.
    unsafe fn bind_tables(&self) {
        for turn in &self.turns {
            let top = [self.top.id];
            let mut tree = vk::WriteDescriptorSetAccelerationStructureKHR::default().acceleration_structures(&top);
            let whole = |b: &Buffer| [vk::DescriptorBufferInfo::default().buffer(b.id).range(vk::WHOLE_SIZE)];
            let lists = [whole(&self.points), whole(&self.order), whole(&self.kinds), whole(&turn.scene), whole(&self.list)];
            let write = |at: u32, ty| vk::WriteDescriptorSet::default().dst_set(turn.set).dst_binding(at).descriptor_type(ty);
            let storage = vk::DescriptorType::STORAGE_BUFFER;
            let writes = [
                write(0, vk::DescriptorType::ACCELERATION_STRUCTURE_KHR).descriptor_count(1).push_next(&mut tree),
                write(1, storage).buffer_info(&lists[0]),
                write(2, storage).buffer_info(&lists[1]),
                write(3, storage).buffer_info(&lists[2]),
                write(8, vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&lists[3]),
                write(9, storage).buffer_info(&lists[4]),
            ];
            self.card.device.update_descriptor_sets(&writes, &[]);
        }
    }

    /// The pictures at this size, made anew when it is another.
    pub(in super::super) fn fit(&mut self, gl: &Gl, size: (i32, i32)) -> Result<&Sheets, String> {
        let same = self.sheets.as_ref().is_some_and(|s| (s.place.picture.width, s.place.picture.height) == size);
        if self.signals.is_none() {
            self.signals = Some([self.card.signal()?, self.card.signal()?]);
        }
        if !same {
            self.drop_sheets(gl);
            let c = &self.card;
            let sheets = Sheets { place: c.share(gl, size, true)?, faces: c.share(gl, size, false)?, sun: c.share(gl, size, false)?, light: c.share(gl, size, false)? };
            // SAFETY: nothing uses the sets now, and the pictures live as
            // long as they are bound.
            unsafe {
                for turn in &self.turns {
                    for (n, sheet) in sheets.all().into_iter().enumerate() {
                        let info = [vk::DescriptorImageInfo::default().image_view(sheet.view).image_layout(vk::ImageLayout::GENERAL)];
                        let write = vk::WriteDescriptorSet::default().dst_set(turn.set).dst_binding(4 + n as u32).descriptor_type(vk::DescriptorType::STORAGE_IMAGE).image_info(&info);
                        c.device.update_descriptor_sets(&[write], &[]);
                    }
                }
                once(c, self.pool, |commands| {
                    let all = sheets.all().map(|s| owned(s, vk::ImageLayout::UNDEFINED, (vk::QUEUE_FAMILY_IGNORED, vk::QUEUE_FAMILY_IGNORED)));
                    barrier(c, commands, &all);
                    let all = sheets.all().map(|s| owned(s, vk::ImageLayout::GENERAL, (c.family, vk::QUEUE_FAMILY_EXTERNAL)));
                    barrier(c, commands, &all);
                })?;
            }
            self.sheets = Some(sheets);
        }
        self.sheets.as_ref().ok_or_else(|| "no pictures".into())
    }

    /// Follow the light of a picture whose `place` and `faces` OpenGL has
    /// drawn. From here on it can use the other two.
    pub(in super::super) fn trace<S: Copy>(&mut self, gl: &Gl, scene: &S, moving: impl Iterator<Item = Thing>) -> Result<(), String> {
        let (Some(sheets), Some([given, taken])) = (&self.sheets, &self.signals) else { return Err("no pictures".into()) };
        let (wide, high) = (sheets.place.picture.width as u32, sheets.place.picture.height as u32);
        let turn = &self.turns[self.turn];
        self.turn = (self.turn + 1) % self.turns.len();
        let (c, d) = (&self.card, &self.card.device);
        // SAFETY: the card is through with what this turn's buffers held,
        // which is what is waited for. What is recorded only uses what lives
        // as long as this does.
        unsafe {
            d.wait_for_fences(&[turn.done], true, 2_000_000_000).map_err(said)?;
            let mut list: Vec<_> = moving.take(self.room - self.still).map(|t| placed(&self.shapes, &t, 2)).collect();
            let count = (self.still + list.len()) as u32;
            if !list.is_empty() {
                turn.things.write((self.still * size_of::<vk::AccelerationStructureInstanceKHR>()) as u64, &list);
                list.clear();
            }
            turn.scene.write(0, std::slice::from_ref(scene));

            d.begin_command_buffer(turn.commands, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(said)?;
            let geometry = [instances(turn.things.address)];
            let info = top_info(&geometry).dst_acceleration_structure(self.top.id).scratch_data(vk::DeviceOrHostAddressKHR { device_address: self.bench.address.next_multiple_of(c.grain) });
            let range = [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(count)];
            c.builds.cmd_build_acceleration_structures(turn.commands, &[info], &[&range]);
            let built = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::ACCELERATION_STRUCTURE_WRITE_KHR).dst_access_mask(vk::AccessFlags::ACCELERATION_STRUCTURE_READ_KHR);
            d.cmd_pipeline_barrier(turn.commands, vk::PipelineStageFlags::ACCELERATION_STRUCTURE_BUILD_KHR, vk::PipelineStageFlags::COMPUTE_SHADER, vk::DependencyFlags::empty(), &[built], &[], &[]);
            barrier(c, turn.commands, &sheets.all().map(|s| owned(s, vk::ImageLayout::GENERAL, (vk::QUEUE_FAMILY_EXTERNAL, c.family))));
            d.cmd_bind_pipeline(turn.commands, vk::PipelineBindPoint::COMPUTE, self.trace);
            d.cmd_bind_descriptor_sets(turn.commands, vk::PipelineBindPoint::COMPUTE, self.pipes, 0, &[turn.set], &[]);
            d.cmd_dispatch(turn.commands, wide.div_ceil(8), high.div_ceil(8), 1);
            barrier(c, turn.commands, &sheets.all().map(|s| owned(s, vk::ImageLayout::GENERAL, (c.family, vk::QUEUE_FAMILY_EXTERNAL))));
            d.end_command_buffer(turn.commands).map_err(said)?;

            c.give(gl, given, &[&sheets.place, &sheets.faces]);
            let (wait, commands, tell) = ([given.id], [turn.commands], [taken.id]);
            let submit = vk::SubmitInfo::default().wait_semaphores(&wait).wait_dst_stage_mask(&[vk::PipelineStageFlags::ALL_COMMANDS]).command_buffers(&commands).signal_semaphores(&tell);
            d.reset_fences(&[turn.done]).map_err(said)?;
            d.queue_submit(c.queue, &[submit], turn.done).map_err(said)?;
            c.take(taken, &sheets.all());
        }
        Ok(())
    }

    fn drop_sheets(&mut self, gl: &Gl) {
        if let Some(Sheets { place, faces, sun, light }) = self.sheets.take() {
            // SAFETY: both sides are waited for, so neither uses them.
            unsafe {
                gl.finish();
                let _ = self.card.device.device_wait_idle();
            }
            for sheet in [place, faces, sun, light] {
                self.card.drop_shared(gl, sheet);
            }
        }
    }

    pub(in super::super) fn close(mut self, gl: &Gl) {
        self.drop_sheets(gl);
        let c = &self.card;
        // SAFETY: nothing runs any more, and each is dropped once.
        unsafe {
            gl.finish();
            let _ = c.device.device_wait_idle();
            for tree in self.shapes.iter().chain([&self.top]) {
                c.builds.destroy_acceleration_structure(tree.id, None);
            }
            c.device.destroy_pipeline(self.trace, None);
            c.device.destroy_pipeline_layout(self.pipes, None);
            c.device.destroy_descriptor_pool(self.sets, None);
            c.device.destroy_descriptor_set_layout(self.layout, None);
            c.device.destroy_command_pool(self.pool, None);
        }
        self.signals.into_iter().flatten().for_each(|signal| c.drop_signal(signal));
        let mut buffers = vec![self.top.held, self.bench, self.points, self.order, self.kinds, self.list];
        buffers.extend(self.shapes.into_iter().map(|t| t.held));
        for turn in self.turns {
            // SAFETY: as above.
            unsafe { c.device.destroy_fence(turn.done, None) };
            buffers.extend([turn.things, turn.scene]);
        }
        for buffer in buffers {
            c.drop_buffer(buffer);
        }
        self.card.close();
    }
}

/// What a ray that meets it is told: its shape and its color, in the 24 bits
/// there are for that.
fn named(thing: &Thing) -> u32 {
    debug_assert!(thing.shape < 1 << 16 && thing.hue < 1 << 8);
    thing.shape as u32 | thing.hue << 16
}

/// `mask` says which rays meet it: 0xFF is all of them.
fn placed(shapes: &[Tree], thing: &Thing, mask: u8) -> vk::AccelerationStructureInstanceKHR {
    vk::AccelerationStructureInstanceKHR {
        transform: vk::TransformMatrixKHR { matrix: thing.stands },
        instance_custom_index_and_mask: vk::Packed24_8::new(named(thing), mask),
        instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(0, vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE.as_raw() as u8),
        acceleration_structure_reference: vk::AccelerationStructureReferenceKHR { device_handle: shapes[thing.shape].address },
    }
}

/// How `sheet` goes from one layout and owner to the next.
fn owned<'a>(sheet: &Shared, was: vk::ImageLayout, (from, to): (u32, u32)) -> vk::ImageMemoryBarrier<'a> {
    let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
    vk::ImageMemoryBarrier::default()
        .src_access_mask(all)
        .dst_access_mask(all)
        .old_layout(was)
        .new_layout(vk::ImageLayout::GENERAL)
        .src_queue_family_index(from)
        .dst_queue_family_index(to)
        .image(sheet.image)
        .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1))
}

unsafe fn barrier(card: &Card, commands: vk::CommandBuffer, sheets: &[vk::ImageMemoryBarrier]) {
    let all = vk::PipelineStageFlags::ALL_COMMANDS;
    card.device.cmd_pipeline_barrier(commands, all, all, vk::DependencyFlags::empty(), &[], &[], sheets);
}

/// Record something, have it done and wait for it.
unsafe fn once(card: &Card, pool: vk::CommandPool, record: impl FnOnce(vk::CommandBuffer)) -> Result<(), String> {
    let d = &card.device;
    let commands = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1)).map_err(said)?;
    d.begin_command_buffer(commands[0], &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(said)?;
    record(commands[0]);
    d.end_command_buffer(commands[0]).map_err(said)?;
    d.queue_submit(card.queue, &[vk::SubmitInfo::default().command_buffers(&commands)], vk::Fence::null()).map_err(said)?;
    d.queue_wait_idle(card.queue).map_err(said)?;
    d.free_command_buffers(pool, &commands);
    Ok(())
}

/// What stands for a shape that has nothing to it, as the crest of a dove: a
/// tree is not built of no points. No ray meets a face without a size.
fn nothing() -> Shape {
    let mut one = Shape::default();
    let at = one.point([0.0; 3], [0.0, 0.0, 1.0], [0.0; 4]);
    one.face(at, at, at);
    one
}

/// The lists the shader looks up what a ray has hit in.
fn tables(card: &Card, shapes: &[(&Shape, u32)], tint: fn([f32; 4]) -> [f32; 4]) -> Result<(Buffer, Buffer, Buffer), String> {
    let (all, corners) = shapes.iter().fold((0, 0), |(p, o), (s, _)| (p + s.len(), o + s.order.len()));
    let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
    let points = card.buffer(8 * all as u64, storage, true)?;
    let order = card.buffer(4 * corners as u64, storage, true)?;
    let kinds = card.buffer(16 * shapes.len() as u64, storage, true)?;
    let (mut p, mut o) = (0_u64, 0_u64);
    for (n, (shape, how)) in shapes.iter().enumerate() {
        kinds.write(16 * n as u64, &[o as u32, p as u32, *how, 0]);
        let few: Vec<[u32; 2]> = shape.points.as_chunks::<POINT>().0.iter().map(|v| [folded([v[3], v[4], v[5]]), bytes4(tint([v[6], v[7], v[8], v[9]]))]).collect();
        points.write(8 * p, &few);
        order.write(4 * o, &shape.order);
        p += few.len() as u64;
        o += shape.order.len() as u64;
    }
    Ok((points, order, kinds))
}

/// A tree for each of the shapes.
unsafe fn grow(card: &Card, pool: vk::CommandPool, shapes: &[(&Shape, u32)]) -> Result<Vec<Tree>, String> {
    let mut trees = Vec::with_capacity(shapes.len());
    let mut left = shapes;
    while !left.is_empty() {
        let (mut many, mut triangles) = (0, 0);
        while many < left.len() && (many == 0 || triangles + left[many].0.order.len() / 3 <= AT_ONCE) {
            triangles += left[many].0.order.len() / 3;
            many += 1;
        }
        trees.extend(grow_some(card, pool, &left[..many])?);
        left = &left[many..];
    }
    Ok(trees)
}

unsafe fn grow_some(card: &Card, pool: vk::CommandPool, shapes: &[(&Shape, u32)]) -> Result<Vec<Tree>, String> {
    let input = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
    let mut loose = Vec::new();
    let mut geometries = Vec::new();
    for (shape, _) in shapes {
        let places: Vec<V3> = shape.points.as_chunks::<POINT>().0.iter().map(|p| [p[0], p[1], p[2]]).collect();
        let points = card.buffer(12 * places.len() as u64, input, true)?;
        points.write(0, &places);
        let order = card.buffer(4 * shape.order.len() as u64, input, true)?;
        order.write(0, &shape.order);
        let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
            .vertex_format(vk::Format::R32G32B32_SFLOAT)
            .vertex_data(vk::DeviceOrHostAddressConstKHR { device_address: points.address })
            .vertex_stride(12)
            .max_vertex(places.len() as u32 - 1)
            .index_type(vk::IndexType::UINT32)
            .index_data(vk::DeviceOrHostAddressConstKHR { device_address: order.address });
        geometries.push([vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .flags(vk::GeometryFlagsKHR::OPAQUE)
            .geometry(vk::AccelerationStructureGeometryDataKHR { triangles })]);
        loose.extend([points, order]);
    }
    let bottom = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;
    let compacts = vk::BuildAccelerationStructureFlagsKHR::ALLOW_COMPACTION | vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;
    let mut infos = Vec::new();
    let (mut rough, mut offsets, mut bench) = (Vec::new(), Vec::new(), 0_u64);
    for (geometry, (shape, _)) in geometries.iter().zip(shapes) {
        let info = vk::AccelerationStructureBuildGeometryInfoKHR::default().ty(bottom).flags(compacts).mode(vk::BuildAccelerationStructureModeKHR::BUILD).geometries(geometry);
        let sizes = sizes(card, &info, (shape.order.len() / 3) as u32);
        let tree = tree(card, bottom, sizes.acceleration_structure_size)?;
        offsets.push(bench);
        bench = (bench + sizes.build_scratch_size).next_multiple_of(card.grain);
        infos.push(info.dst_acceleration_structure(tree.id));
        rough.push(tree);
    }
    let work = card.buffer(bench + card.grain, vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
    let start = work.address.next_multiple_of(card.grain);
    let infos: Vec<_> = infos.into_iter().zip(offsets).map(|(i, at)| i.scratch_data(vk::DeviceOrHostAddressKHR { device_address: start + at })).collect();
    let ranges: Vec<_> = shapes.iter().map(|(s, _)| [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count((s.order.len() / 3) as u32)]).collect();
    let ranges: Vec<&[_]> = ranges.iter().map(|r| &r[..]).collect();
    let d = &card.device;
    let kind = vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR;
    let asked = d.create_query_pool(&vk::QueryPoolCreateInfo::default().query_type(kind).query_count(rough.len() as u32), None).map_err(said)?;
    let ids: Vec<_> = rough.iter().map(|t| t.id).collect();
    once(card, pool, |commands| {
        d.cmd_reset_query_pool(commands, asked, 0, ids.len() as u32);
        card.builds.cmd_build_acceleration_structures(commands, &infos, &ranges);
        let stage = vk::PipelineStageFlags::ACCELERATION_STRUCTURE_BUILD_KHR;
        let built = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::ACCELERATION_STRUCTURE_WRITE_KHR).dst_access_mask(vk::AccessFlags::ACCELERATION_STRUCTURE_READ_KHR);
        d.cmd_pipeline_barrier(commands, stage, stage, vk::DependencyFlags::empty(), &[built], &[], &[]);
        card.builds.cmd_write_acceleration_structures_properties(commands, &ids, kind, asked, 0);
    })?;
    // Half of what a tree is built in is only room it might have needed.
    let mut small = vec![0_u64; rough.len()];
    d.get_query_pool_results(asked, 0, &mut small, vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT).map_err(said)?;
    d.destroy_query_pool(asked, None);
    let trees = small.iter().map(|size| tree(card, bottom, *size)).collect::<Result<Vec<_>, _>>()?;
    once(card, pool, |commands| {
        for (from, to) in rough.iter().zip(&trees) {
            card.builds.cmd_copy_acceleration_structure(commands, &vk::CopyAccelerationStructureInfoKHR::default().src(from.id).dst(to.id).mode(vk::CopyAccelerationStructureModeKHR::COMPACT));
        }
    })?;
    for tree in rough {
        card.builds.destroy_acceleration_structure(tree.id, None);
        card.drop_buffer(tree.held);
    }
    loose.into_iter().chain([work]).for_each(|b| card.drop_buffer(b));
    Ok(trees)
}

unsafe fn sizes(card: &Card, info: &vk::AccelerationStructureBuildGeometryInfoKHR, count: u32) -> vk::AccelerationStructureBuildSizesInfoKHR<'static> {
    let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
    card.builds.get_acceleration_structure_build_sizes(vk::AccelerationStructureBuildTypeKHR::DEVICE, info, &[count], &mut sizes);
    sizes
}

unsafe fn tree(card: &Card, ty: vk::AccelerationStructureTypeKHR, size: u64) -> Result<Tree, String> {
    let held = card.buffer(size, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR, false)?;
    let id = card.builds.create_acceleration_structure(&vk::AccelerationStructureCreateInfoKHR::default().buffer(held.id).size(size).ty(ty), None).map_err(said)?;
    let address = card.builds.get_acceleration_structure_device_address(&vk::AccelerationStructureDeviceAddressInfoKHR::default().acceleration_structure(id));
    Ok(Tree { id, held, address })
}

fn instances<'a>(address: u64) -> vk::AccelerationStructureGeometryKHR<'a> {
    let instances = vk::AccelerationStructureGeometryInstancesDataKHR::default().data(vk::DeviceOrHostAddressConstKHR { device_address: address });
    vk::AccelerationStructureGeometryKHR::default().geometry_type(vk::GeometryTypeKHR::INSTANCES).geometry(vk::AccelerationStructureGeometryDataKHR { instances })
}

fn top_info<'a>(geometry: &'a [vk::AccelerationStructureGeometryKHR<'a>]) -> vk::AccelerationStructureBuildGeometryInfoKHR<'a> {
    vk::AccelerationStructureBuildGeometryInfoKHR::default()
        .ty(vk::AccelerationStructureTypeKHR::TOP_LEVEL)
        .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
        .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
        .geometries(geometry)
}

/// The tree over all that stands and swims, built anew for each picture, and
/// room to do that in.
unsafe fn crown(card: &Card, room: usize) -> Result<(Tree, Buffer), String> {
    let geometry = [instances(0)];
    let sizes = sizes(card, &top_info(&geometry), room as u32);
    let bench = card.buffer(sizes.build_scratch_size + card.grain, vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
    Ok((tree(card, vk::AccelerationStructureTypeKHR::TOP_LEVEL, sizes.acceleration_structure_size)?, bench))
}

/// The part of those programs all scenes have.
#[cfg(test)]
pub(in super::super) const TRACING: &str = include_str!("tracing.glsl");

/// What tools/gen-holo-rays.py writes down of the sources it compiles.
#[cfg(test)]
pub(in super::super) fn sum(parts: &[&str]) -> String {
    let source = ["#version 460\n#extension GL_EXT_ray_query : require\n", &parts.concat()].concat();
    let sum = !source.bytes().fold(!0_u32, |sum, b| (0..8).fold(sum ^ u32::from(b), |s, _| s >> 1 ^ (s & 1) * 0xEDB8_8320));
    format!("{sum:08x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compiled shader is of the sources beside it: after a change to
    /// those, run tools/gen-holo-rays.py.
    #[test]
    fn the_compiled_shader_is_up_to_date() {
        assert_eq!(sum(&[TRACING, include_str!("water.glsl"), include_str!("rays.comp")]), include_str!("rays.sum").trim());
        assert_eq!(words(compiled())[0], 0x0723_0203);
    }

    #[test]
    fn a_ray_is_told_which_of_many_shapes_it_met() {
        let stands = [0.0; 12];
        for (shape, hue) in [(0, 0), (127, 1), (300, 15), (65_535, 255)] {
            let what = named(&Thing { shape, hue, stands });
            assert_eq!((what & 0xFFFF, what >> 16 & 0xFF, what >> 24), (shape as u32, hue, 0));
        }
        assert!(!nothing().order.is_empty() && !nothing().points.is_empty());
    }

    #[test]
    fn a_direction_in_four_bytes_is_still_that_one() {
        for n in [[0.0, 0.0, 1.0], [0.6, -0.48, -0.64], [-1.0, 0.0, 0.0]] {
            let (x, y) = (f32::from(folded(n) as u16 as i16) / 32767.0, f32::from((folded(n) >> 16) as u16 as i16) / 32767.0);
            let z = 1.0 - x.abs() - y.abs();
            let v = if z < 0.0 { [(1.0 - y.abs()) * x.signum(), (1.0 - x.abs()) * y.signum(), z] } else { [x, y, z] };
            let v = super::super::super::shape::unit(v);
            assert!((0..3).all(|c| (v[c] - n[c]).abs() < 1e-3), "{n:?} {v:?}");
        }
    }
}
