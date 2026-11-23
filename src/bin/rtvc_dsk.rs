use fatfs::{FileSystem, FsOptions};
use rtvc_core::dsk::{DiskGeometry, TvcDiskImage};
use std::env;
use std::fs::OpenOptions;
use std::io::{self, Read, Seek, Write};
use std::path::PathBuf;
use std::process;

fn print_usage() {
    println!("rtvc-dsk: TVC DOS disk image utility");
    println!("Usage:");
    println!("  rtvc-dsk new <diskfile>          - Create a new, formatted 360K TVC DOS disk");
    println!("  rtvc-dsk new720 <diskfile>       - Create a new, formatted 720K TVC DOS disk");
    println!("  rtvc-dsk format <diskfile>       - Format an existing file as 360K TVC DOS disk");
    println!("  rtvc-dsk format720 <diskfile>    - Format an existing file as 720K TVC DOS disk");
    println!("  rtvc-dsk dir <diskfile:path>     - List directory contents (path defaults to /)");
    println!("  rtvc-dsk cat <diskfile:path>     - Print file contents to stdout");
    println!("  rtvc-dsk get <diskfile:path> [hostfile] - Copy a file out of the disk image");
    println!("  rtvc-dsk put <diskfile:path> <hostfile> - Copy a host file into the disk image");
}

fn parse_target(target: &str) -> (PathBuf, String) {
    // To handle Windows paths like C:\foo.dsk:inner/path we look for the *last* colon,
    // but if it's at index 1 (like C:), we ignore it as a drive letter.
    let colon_idx = target.rfind(':');
    if let Some(idx) = colon_idx {
        if idx == 1 {
            // Probably a drive letter, no inner path
            (target.into(), "/".to_string())
        } else {
            let path = target[..idx].into();
            let mut inner_path = target[idx + 1..].to_string();
            if inner_path.is_empty() {
                inner_path = "/".to_string();
            }
            if !inner_path.starts_with('/') {
                inner_path.insert(0, '/');
            }
            (path, inner_path)
        }
    } else {
        (target.into(), "/".to_string())
    }
}

fn do_format<W: Read + Write + Seek>(stream: W, geometry: DiskGeometry) -> io::Result<()> {
    rtvc_core::dsk::format(stream, geometry)
}

fn open_filesystem(path: &PathBuf) -> io::Result<FileSystem<TvcDiskImage<std::fs::File>>> {
    let file = OpenOptions::new().read(true).write(true).open(path)?;
    let disk = TvcDiskImage::new(file)?;
    FileSystem::new(disk, FsOptions::new())
}

fn read_disk_file(path: &PathBuf, inner_path: &str) -> Vec<u8> {
    let fs = open_filesystem(path).unwrap_or_else(|err| {
        eprintln!("Failed to open filesystem: {err}");
        process::exit(1);
    });
    let root_dir = fs.root_dir();

    if inner_path == "/" {
        eprintln!("Target must be a file inside the disk image");
        process::exit(1);
    }

    let mut f = root_dir.open_file(&inner_path[1..]).unwrap_or_else(|err| {
        eprintln!("Failed to open {inner_path}: {err}");
        process::exit(1);
    });
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).unwrap_or_else(|err| {
        eprintln!("Failed to read {inner_path}: {err}");
        process::exit(1);
    });
    buf
}

fn default_host_path_for_get(inner_path: &str) -> Option<PathBuf> {
    inner_path
        .rsplit('/')
        .find(|part| !part.is_empty())
        .map(PathBuf::from)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        print_usage();
        process::exit(1);
    }

    let cmd = args[1].as_str();
    let target = &args[2];

    match cmd {
        "new" | "new720" => {
            let geometry = if cmd == "new720" {
                DiskGeometry::TVC_720K
            } else {
                DiskGeometry::TVC_360K
            };
            let path: PathBuf = target.into();
            println!(
                "Creating new empty {} disk at: {}",
                geometry.label,
                path.display()
            );
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&path)
                .expect("Failed to create file");

            let blank = vec![0u8; geometry.bytes];
            file.write_all(&blank).expect("Failed to write blank data");
            file.rewind().unwrap();

            do_format(&mut file, geometry).expect("Failed to format volume");
            println!("Disk created and formatted successfully.");
        }
        "format" | "format720" => {
            let geometry = if cmd == "format720" {
                DiskGeometry::TVC_720K
            } else {
                DiskGeometry::TVC_360K
            };
            let path: PathBuf = target.into();
            println!(
                "Formatting existing {} disk at: {}",
                geometry.label,
                path.display()
            );
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .expect("Failed to open file");

            do_format(&mut file, geometry).expect("Failed to format volume");
            println!("Disk formatted successfully.");
        }
        "dir" => {
            let (path, inner_path) = parse_target(target);
            let fs = open_filesystem(&path).unwrap_or_else(|err| {
                eprintln!("Failed to open filesystem: {err}");
                process::exit(1);
            });
            let root_dir = fs.root_dir();

            // Navigate to inner_path...
            // In fatfs, you can use `root_dir.open_dir(&inner_path)` if it's not root
            let dir = if inner_path == "/" {
                root_dir
            } else {
                root_dir
                    .open_dir(&inner_path[1..])
                    .expect("Failed to open directory")
            };

            for entry in dir.iter() {
                let entry = entry.unwrap();
                println!(
                    "{:12} {:8} {}",
                    entry.file_name(),
                    entry.len(),
                    if entry.is_dir() { "<DIR>" } else { "" }
                );
            }
        }
        "cat" => {
            let (path, inner_path) = parse_target(target);
            let buf = read_disk_file(&path, &inner_path);
            std::io::stdout()
                .write_all(&buf)
                .expect("Failed to write to stdout");
        }
        "get" => {
            let (path, inner_path) = parse_target(target);
            let host_path = if args.len() >= 4 {
                PathBuf::from(&args[3])
            } else {
                default_host_path_for_get(&inner_path).unwrap_or_else(|| {
                    eprintln!("get target must include a file name inside the disk image");
                    process::exit(1);
                })
            };
            let data = read_disk_file(&path, &inner_path);
            std::fs::write(&host_path, &data).unwrap_or_else(|err| {
                eprintln!("Failed to write {}: {err}", host_path.display());
                process::exit(1);
            });
            println!(
                "Copied {} byte(s) from {} to {}",
                data.len(),
                inner_path,
                host_path.display()
            );
        }
        "put" => {
            if args.len() < 4 {
                eprintln!("put requires a host file path");
                print_usage();
                process::exit(1);
            }
            let (path, inner_path) = parse_target(target);
            if inner_path == "/" {
                eprintln!("put target must include a file name inside the disk image");
                process::exit(1);
            }
            let host_path = PathBuf::from(&args[3]);
            let data = std::fs::read(&host_path).unwrap_or_else(|err| {
                eprintln!("Failed to read {}: {err}", host_path.display());
                process::exit(1);
            });

            let fs = open_filesystem(&path).unwrap_or_else(|err| {
                eprintln!("Failed to open filesystem: {err}");
                process::exit(1);
            });
            let root_dir = fs.root_dir();
            let inner_name = &inner_path[1..];
            if root_dir.open_file(inner_name).is_ok() {
                root_dir.remove(inner_name).unwrap_or_else(|err| {
                    eprintln!("Failed to replace {inner_path}: {err}");
                    process::exit(1);
                });
            }
            let mut file = root_dir.create_file(inner_name).unwrap_or_else(|err| {
                eprintln!("Failed to create {inner_path}: {err}");
                process::exit(1);
            });
            file.write_all(&data).unwrap_or_else(|err| {
                eprintln!("Failed to write {inner_path}: {err}");
                process::exit(1);
            });
            println!(
                "Copied {} byte(s) from {} to {}",
                data.len(),
                host_path.display(),
                inner_path
            );
        }
        _ => {
            eprintln!("Unknown command: {}", cmd);
            print_usage();
            process::exit(1);
        }
    }
}

#[cfg(test)]
#[path = "rtvc_dsk_tests.rs"]
mod tests;
