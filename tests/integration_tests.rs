use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::tempdir;

fn run_cli_and_compare_expected_file(
    input_files: &[&str],
    args: &[&str],
    expected_file: &str,
) -> Result<(), String> {
    let temp_dir = tempdir().unwrap();
    let output_file = temp_dir.path().join("output.lpl");

    let mut cmd = Command::new("target/debug/lpled");
    for &arg in args {
        cmd.arg(arg);
    }
    cmd.arg("--write").arg(output_file.to_str().unwrap());
    cmd.arg("--");
    for input in input_files {
        cmd.arg(input);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to execute command: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "CLI command failed with exit code: {:?}",
            output.status
        ));
    }

    // let stdout_output = String::from_utf8(output.stdout)
    //     .map_err(|e| format!("Output is not valid UTF-8: {}", e))?;
    let actual_output = fs::read_to_string(&output_file)
        .map_err(|e| format!("Failed to read actual output file: {}", e))?;
    let expected_output = fs::read_to_string(expected_file)
        .map_err(|e| format!("Failed to read expected output file: {}", e))?;

    if expected_output != actual_output {
        let dir_path = Path::new("tests/failed");
        fs::create_dir_all(dir_path)
            .map_err(|e| format!("Failed to create failed directory: {}", e))?;
        let failed_output_file = dir_path.join(Path::new(expected_file).file_name().unwrap());
        fs::copy(&output_file, &failed_output_file)
            .map_err(|e| format!("Failed to copy output_file: {}", e))?;
        eprintln!(
            "Temporary output file copied to:\n\t{}",
            failed_output_file.to_string_lossy()
        );
        eprintln!(
            "Command Arguments:\n\t{}",
            cmd.get_args()
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<String>>()
                .join(" ")
        );

        return Err(format!(
            "Output mismatch!\nExpected:\n{}\nActual:\n{}",
            expected_file,
            input_files.join(", ")
        ));
    }

    Ok(())
}

#[test]
fn test_mario_super() {
    run_cli_and_compare_expected_file(
        &["tests/data/mario.lpl"],
        &[
            "--count",
            "--total",
            "--find-label",
            "Super Mario",
            "--find-db-name",
            "Super",
        ],
        "tests/expected/mario_super.lpl",
    )
    .expect("Test failed");
}

#[test]
fn test_history_u_b_s() {
    run_cli_and_compare_expected_file(
        &["tests/data/history.lpl"],
        &[
            "--count",
            "--total",
            "--find-label",
            "U",
            "--ignore-brackets",
            "--sort",
            "core_name",
            "--sort",
            "label",
        ],
        "tests/expected/history_u_b_s.lpl",
    )
    .expect("Test failed");
}

#[test]
fn test_neogeo_raw_skip_detect_l_replace_paths() {
    run_cli_and_compare_expected_file(
        &["tests/data/neogeo.lpl"],
        &[
            "--count",
            "--total",
            "--raw-input",
            "--raw-output",
            "--literal-text",
            "--any-match",
            "--skip-core-path",
            "DETECT",
            "--skip-core-name",
            "DETECT",
            "--replace-first",
            "--replace",
            "/home/tuncay/=/home/user/",
            "--replace-path",
            "/Emulation/Roms/neogeo/neogeo_neo/=/roms/neogeo/",
        ],
        "tests/expected/neogeo_raw_skip_detect_l_replace_paths.lpl",
    )
    .expect("Test failed");
}

#[test]
// TODO: Currently fails on Windows, because origin value is converted to Windows representation.
// And the expected file compared to has Linux representation.
#[cfg(target_os = "linux")]
fn test_fzero_mario_o_u_db_name_s_path_slices() {
    run_cli_and_compare_expected_file(
        &["tests/data/fzero.lpl", "tests/data/mario.lpl"],
        &[
            "--count",
            "--total",
            "--with-origin",
            "--uniq",
            "db_name",
            "--sort",
            "path",
            "--slice",
            "6..9",
            "--slice",
            "2",
        ],
        "tests/expected/fzero_mario_o_u_db_name_s_path_slices.lpl",
    )
    .expect("Test failed");
}

#[test]
fn test_3files_s_u_origin() {
    run_cli_and_compare_expected_file(
        &[
            "tests/data/mario.lpl",
            "tests/data/neogeo.lpl",
            "tests/data/fzero.lpl",
        ],
        &["--count", "--total", "--sort", "origin", "--uniq", "origin"],
        "tests/expected/3files_s_u_origin.lpl",
    )
    .expect("Test failed");
}

#[test]
fn test_3files_template_s_b() {
    run_cli_and_compare_expected_file(
        &[
            "tests/data/fzero.lpl",
            "tests/data/mario.lpl",
            "tests/data/neogeo.lpl",
        ],
        &[
            "--count",
            "--total",
            "--template",
            r"{label}\n\t{core_name}\n\n{/items}Total: {total}",
            "--find-label",
            "^S",
            "--normalize-strip-brackets",
            "label",
        ],
        "tests/expected/3files_template_s_b.txt",
    )
    .expect("Test failed");
}
