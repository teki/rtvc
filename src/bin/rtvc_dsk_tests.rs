use super::*;

#[test]
fn get_default_output_path_uses_disk_file_name() {
    assert_eq!(
        default_host_path_for_get("/DIR/HELLO.TXT"),
        Some(PathBuf::from("HELLO.TXT"))
    );
    assert_eq!(default_host_path_for_get("/"), None);
}
