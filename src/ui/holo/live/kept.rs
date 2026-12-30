//! What a scene is built of, kept on disk. Putting a large one together takes
//! up to three seconds on every core there is, and comes out the same each
//! time but for what the animals in it do, so it is done once for each version
//! of the code that does it.
//!
//! A file has the key of that code, then every part as it lies in memory, and
//! the sum of all of it at its end. One that is not whole, or that the disk
//! has changed, is as good as none: the scene is built again.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use flate2::Crc;

/// Which code builds the scenes, by its text: see build.rs.
const KEY: Option<&str> = option_env!("HYLKI_SCENES");
/// All of them together may take this much. The one looked at longest ago goes
/// first.
const MOST: u64 = 1_000_000_000;
/// One that was not looked at for so long goes in any case.
const LONG: Duration = Duration::from_secs(60 * 24 * 3600);
/// And one that is not finished by then never will be.
const PART: Duration = Duration::from_secs(3600);
/// Nothing is kept on a disk with less room than this.
const LEFT: u64 = 10_000_000_000;
/// A scene is written once it has come up, which this gives it time for.
const WAIT: Duration = Duration::from_secs(4);

/// Where a scene goes to.
pub(super) struct Out<W: Write> {
    to: W,
    sum: Crc,
    /// The first thing that went wrong.
    wrong: Option<io::Error>,
}

/// Where one comes from.
pub(super) struct In<R: Read> {
    from: R,
    sum: Crc,
    /// The bytes that are still to come.
    left: u64,
}

impl<W: Write> Out<W> {
    fn new(to: W) -> Self {
        Self { to, sum: Crc::new(), wrong: None }
    }

    fn bytes(&mut self, bytes: &[u8]) {
        if self.wrong.is_none() {
            // In parts, so that what is summed up is still at hand to write.
            for part in bytes.chunks(1 << 18) {
                self.sum.update(part);
                if let Err(e) = self.to.write_all(part) {
                    self.wrong = Some(e);
                    return;
                }
            }
        }
    }
}

impl<R: Read> In<R> {
    fn new(from: R, left: u64) -> Self {
        Self { from, sum: Crc::new(), left }
    }

    /// `into`, filled.
    fn bytes(&mut self, into: &mut [u8]) -> Option<()> {
        self.left = self.left.checked_sub(into.len() as u64)?;
        for part in into.chunks_mut(1 << 18) {
            self.from.read_exact(part).ok()?;
            self.sum.update(part);
        }
        Some(())
    }

    /// How many of something there are, each at least a byte.
    fn count(&mut self) -> Option<usize> {
        let n = u64::get(self)?;
        (n <= self.left).then_some(n as usize)
    }
}

/// Something that can be kept.
pub(super) trait Keep: Sized {
    fn put<W: Write>(&self, to: &mut Out<W>);
    fn get<R: Read>(from: &mut In<R>) -> Option<Self>;

    /// Many of them one after the other, which numbers do in one go.
    fn put_all<W: Write>(all: &[Self], to: &mut Out<W>) {
        all.iter().for_each(|one| one.put(to));
    }

    fn get_all<R: Read>(count: usize, from: &mut In<R>) -> Option<Vec<Self>> {
        (0..count).map(|_| Self::get(from)).collect()
    }
}

macro_rules! numbers {
    ($($number:ty),*) => {$(
        impl Keep for $number {
            fn put<W: Write>(&self, to: &mut Out<W>) {
                to.bytes(&self.to_ne_bytes());
            }

            fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
                let mut bytes = [0; size_of::<Self>()];
                from.bytes(&mut bytes)?;
                Some(Self::from_ne_bytes(bytes))
            }

            fn put_all<W: Write>(all: &[Self], to: &mut Out<W>) {
                // SAFETY: a number has no gaps, so all of it can be read as
                // bytes.
                to.bytes(unsafe { std::slice::from_raw_parts(all.as_ptr().cast(), size_of_val(all)) });
            }

            fn get_all<R: Read>(count: usize, from: &mut In<R>) -> Option<Vec<Self>> {
                if count as u64 * size_of::<Self>() as u64 > from.left {
                    return None;
                }
                let mut all = vec![<$number>::default(); count];
                // SAFETY: as above, and any bytes are a number.
                from.bytes(unsafe { std::slice::from_raw_parts_mut(all.as_mut_ptr().cast(), size_of_val(&all[..])) })?;
                Some(all)
            }
        }
    )*};
}

numbers!(u8, i32, u32, u64, f32);

impl Keep for usize {
    fn put<W: Write>(&self, to: &mut Out<W>) {
        (*self as u64).put(to);
    }

    fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
        u64::get(from)?.try_into().ok()
    }
}

impl Keep for bool {
    fn put<W: Write>(&self, to: &mut Out<W>) {
        u8::from(*self).put(to);
    }

    fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
        Some(u8::get(from)? != 0)
    }
}

impl<T: Keep> Keep for Vec<T> {
    fn put<W: Write>(&self, to: &mut Out<W>) {
        self.len().put(to);
        T::put_all(self, to);
    }

    fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
        let count = from.count()?;
        T::get_all(count, from)
    }
}

impl<T: Keep, const N: usize> Keep for [T; N] {
    fn put<W: Write>(&self, to: &mut Out<W>) {
        T::put_all(self, to);
    }

    fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
        let all: [Option<T>; N] = std::array::from_fn(|_| T::get(from));
        all.iter().all(Option::is_some).then(|| all.map(|one| one.expect("it is there")))
    }

    fn put_all<W: Write>(all: &[Self], to: &mut Out<W>) {
        T::put_all(all.as_flattened(), to);
    }
}

impl<T: Keep> Keep for std::sync::Arc<T> {
    fn put<W: Write>(&self, to: &mut Out<W>) {
        T::put(self, to);
    }

    fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
        T::get(from).map(Self::new)
    }
}

macro_rules! several {
    ($($one:ident $n:tt),*) => {
        impl<$($one: Keep),*> Keep for ($($one,)*) {
            fn put<W: Write>(&self, to: &mut Out<W>) {
                $(self.$n.put(to);)*
            }

            fn get<R: Read>(from: &mut In<R>) -> Option<Self> {
                Some(($($one::get(from)?,)*))
            }
        }
    };
}

several!(A 0, B 1);
several!(A 0, B 1, C 2);
several!(A 0, B 1, C 2, D 3);

/// Something is kept by all of its parts, but for those that are `new` each
/// time.
macro_rules! keeps {
    ($($what:ident)::+ { $($part:ident),* $(; $($made:ident),*)? }) => {
        impl $crate::ui::holo::live::kept::Keep for $($what)::+ {
            fn put<W: std::io::Write>(&self, to: &mut $crate::ui::holo::live::kept::Out<W>) {
                $($crate::ui::holo::live::kept::Keep::put(&self.$part, to);)*
            }

            fn get<R: std::io::Read>(from: &mut $crate::ui::holo::live::kept::In<R>) -> Option<Self> {
                $(let $part = $crate::ui::holo::live::kept::Keep::get(from)?;)*
                Some(Self { $($part,)* $($($made: Default::default(),)*)? })
            }
        }
    };
}
pub(super) use keeps;

/// The bytes of `what`, between the key and the sum.
fn write<W: Write>(to: W, key: &str, what: &impl Keep) -> io::Result<()> {
    let mut out = Out::new(to);
    out.bytes(key.as_bytes());
    what.put(&mut out);
    let sum = out.sum.sum();
    sum.put(&mut out);
    match out.wrong {
        Some(why) => Err(why),
        None => out.to.flush(),
    }
}

/// What `write` made of it, if `from` has all of its `size` bytes.
fn read<T: Keep>(from: impl Read, key: &str, size: u64) -> Option<T> {
    let mut all = In::new(from, size);
    let mut of = vec![0; key.len()];
    all.bytes(&mut of)?;
    if of != key.as_bytes() {
        return None;
    }
    let what = T::get(&mut all)?;
    let sum = all.sum.sum();
    (u32::get(&mut all)? == sum && all.left == 0).then_some(what)
}

fn folder() -> PathBuf {
    gtk::glib::user_cache_dir().join("hylki").join("scenes")
}

/// The scene `name` as it was kept.
pub(super) fn fetch<T: Keep>(name: &str) -> Option<T> {
    let key = KEY?;
    let path = folder().join(name);
    let file = File::open(&path).ok()?;
    let size = file.metadata().ok()?.len();
    let what = read(BufReader::new(&file), key, size);
    if what.is_none() {
        tracing::debug!(target: "hylki::holo", "{name} is of another version, or not whole");
    }
    // For `clear` to go by.
    let _ = file.set_modified(SystemTime::now());
    what
}

/// Keep `what` as the scene `name`, on a thread of its own and by and by.
pub(super) fn keep<T: Keep + Send + Sync + 'static>(name: &'static str, what: std::sync::Arc<T>) {
    let Some(key) = KEY else { return };
    std::thread::spawn(move || {
        super::step_back();
        std::thread::sleep(WAIT);
        // One after the other, and none for the second time.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let folder = folder();
        if is_of(&folder.join(name), key) {
            return;
        }
        match store(&folder, name, key, &*what) {
            Ok(size) => tracing::debug!(target: "hylki::holo", "{name} is kept, {} MB", size / 1_000_000),
            Err(why) => tracing::info!(target: "hylki::holo", "{name} is not kept: {why}"),
        }
        clear(&folder, key, name, MOST);
    });
}

/// Take away what is of no more use, such as what another version made.
pub(super) fn tidy() {
    if let Some(key) = KEY {
        clear(&folder(), key, "", MOST);
    }
}

fn is_of(path: &Path, key: &str) -> bool {
    let mut of = vec![0; key.len()];
    File::open(path).and_then(|mut f| f.read_exact(&mut of)).is_ok() && of == key.as_bytes()
}

/// The room there is on the disk `folder` is on.
fn room(folder: &Path) -> io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(folder.as_os_str().as_bytes())?;
    // SAFETY: a plain call with a path that ends as C has it, and room for the
    // answer.
    unsafe {
        let mut about: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut about) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(about.f_bavail as u64 * about.f_frsize as u64)
    }
}

/// Write it beside where it belongs, and put it there once it is whole.
fn store(folder: &Path, name: &str, key: &str, what: &impl Keep) -> io::Result<u64> {
    fs::create_dir_all(folder)?;
    if room(folder)? < LEFT {
        return Err(io::Error::other("the disk is nearly full"));
    }
    let aside = folder.join(format!("{name}.part"));
    let done = File::create(&aside).and_then(|file| {
        write(BufWriter::new(&file), key, what)?;
        fs::rename(&aside, folder.join(name))?;
        Ok(file.metadata()?.len())
    });
    if done.is_err() {
        let _ = fs::remove_file(&aside);
    }
    done
}

/// Take away what was never finished, what has another key or was not looked at
/// for long, and the scenes looked at longest ago until the others are no more
/// than `most` bytes. `but` stays.
fn clear(folder: &Path, key: &str, but: &str, most: u64) {
    let Ok(all) = fs::read_dir(folder) else { return };
    let mut all: Vec<(SystemTime, u64, PathBuf)> = all
        .flatten()
        .filter_map(|file| file.metadata().ok().filter(|m| m.is_file()).and_then(|m| Some((m.modified().ok()?, m.len(), file.path()))))
        .collect();
    all.retain(|(at, _, path)| {
        // Another Hylki may be writing it right now.
        let ago = at.elapsed().unwrap_or_default();
        let stays = if path.extension().is_some_and(|e| e == "part") { ago < PART } else { ago < LONG && is_of(path, key) };
        stays || fs::remove_file(path).is_err()
    });
    all.sort();
    let mut total: u64 = all.iter().map(|(_, size, _)| size).sum();
    for (_, size, path) in all.iter().filter(|(_, _, path)| path.file_name().is_none_or(|name| name != but)) {
        if total <= most {
            break;
        }
        total -= size;
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, PartialEq)]
    struct Thing {
        points: Vec<f32>,
        stands: Vec<(f32, [[f32; 4]; 2], usize)>,
        solid: Vec<bool>,
        lids: [Vec<u32>; 2],
        many: Vec<Vec<[f32; 3]>>,
        birds: Vec<u32>,
    }
    keeps!(Thing { points, stands, solid, lids, many; birds });

    fn thing() -> Thing {
        Thing {
            points: (0..90_000).map(|n| (n as f32).sin()).collect(),
            stands: vec![(0.5, [[1.0, 2.0, 3.0, 4.0], [5.0; 4]], 7), (f32::MIN_POSITIVE, [[0.0; 4]; 2], usize::MAX)],
            solid: vec![true, false, true],
            lids: [vec![1, 2, 3], Vec::new()],
            many: vec![vec![[1.0, 2.0, 3.0]; 5], Vec::new()],
            birds: Vec::new(),
        }
    }

    fn written(what: &Thing) -> Vec<u8> {
        let mut bytes = Vec::new();
        write(&mut bytes, "one", what).expect("there is room");
        bytes
    }

    #[test]
    fn it_comes_back_as_it_was_but_for_what_is_new() {
        let with = Thing { birds: vec![1, 2], ..thing() };
        let bytes = written(&with);
        assert_eq!(read::<Thing>(&bytes[..], "one", bytes.len() as u64), Some(thing()));
    }

    #[test]
    fn one_that_is_not_whole_is_none() {
        let bytes = written(&thing());
        let size = bytes.len();
        assert!(read::<Thing>(&bytes[..], "two", size as u64).is_none());
        for cut in [0, 2, 3, 8, 11, 400, size / 2, size - 5, size - 1] {
            assert!(read::<Thing>(&bytes[..cut], "one", cut as u64).is_none(), "{cut}");
        }
        // A byte that is another one, and one too many. A count that is far
        // too high does not take the memory for that.
        for at in [3, 10, 500, size / 2, size - 1] {
            let mut bytes = bytes.clone();
            bytes[at] ^= 0x41;
            assert!(read::<Thing>(&bytes[..], "one", size as u64).is_none(), "{at}");
        }
        let longer = [&bytes[..], &[0]].concat();
        assert!(read::<Thing>(&longer[..], "one", longer.len() as u64).is_none());
    }

    #[test]
    fn the_ones_not_looked_at_go_first() {
        let folder = std::env::temp_dir().join(format!("hylki-scenes-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let is = |name: &str| folder.join(name).exists();
        let day = 24 * 3600;
        for (name, key, ago) in [("old", "one", 300), ("new", "one", 10), ("middle", "one", 200), ("half.part", "one", day), ("writes.part", "one", 5), ("other", "two", 5), ("ages", "one", 90 * day)] {
            fs::write(folder.join(name), [key.as_bytes(), &[0; 97]].concat()).expect("a file");
            let file = File::options().write(true).open(folder.join(name)).expect("the file");
            file.set_modified(SystemTime::now() - Duration::from_secs(ago)).expect("its time");
        }
        clear(&folder, "one", "old", 350);
        assert!(is("old") && !is("middle") && is("new") && is("writes.part"));
        assert!(!is("half.part") && !is("other") && !is("ages"));
        clear(&folder, "one", "new", 250);
        assert!(!is("old") && is("new"));
        fs::remove_dir_all(&folder).expect("the folder");
    }
}
