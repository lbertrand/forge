use std::path::Path;

pub fn verify_furnace_running_in_dir(dir: &Path) -> bool {

    dir.join("forge/furnace.lock").exists()

}



pub fn ensure_furnace_running_in_dir(dir: &Path) -> anyhow::Result<()> {



    let exe = std::env::current_exe()?;



    let mut cmd = std::process::Command::new(exe);



    cmd.arg("furnace");



    ensure_furnace_running_ext(dir, cmd)



}







pub fn ensure_furnace_running_ext(dir: &Path, mut cmd: std::process::Command) -> anyhow::Result<()> {



    if verify_furnace_running_in_dir(dir) {



        return Ok(());



    }







    let mut child = cmd



        .current_dir(dir)



        .stdout(std::process::Stdio::null())



        .stderr(std::process::Stdio::null())



        .spawn()?;







    // Verify availability



    for _ in 0..50 {



        if verify_furnace_running_in_dir(dir) {



            return Ok(());



        }



        if let Ok(Some(_)) = child.try_wait() {



            // In tests, the command might finish quickly after creating the file



            if verify_furnace_running_in_dir(dir) {



                return Ok(());



            }



            anyhow::bail!("Furnace process exited unexpectedly");



        }



        std::thread::sleep(std::time::Duration::from_millis(50));



    }







    anyhow::bail!("Timeout waiting for Furnace to start")



}











#[cfg(test)]

mod tests {

    use super::*;

    use tempfile::tempdir;

    use std::fs;



    #[test]

    fn test_verify_furnace_running_no_lock() {

        let temp_dir = tempdir().unwrap();

        assert!(!verify_furnace_running_in_dir(temp_dir.path()));

    }



    #[test]

    fn test_verify_furnace_running_with_lock() {

        let temp_dir = tempdir().unwrap();

        let forge_dir = temp_dir.path().join("forge");

        fs::create_dir_all(&forge_dir).unwrap();

        fs::write(forge_dir.join("furnace.lock"), "1234").unwrap();

        

        assert!(verify_furnace_running_in_dir(temp_dir.path()));

    }



        #[test]



        fn test_ensure_furnace_running_launches_if_down() {



            let temp_dir = tempdir().unwrap();



            let forge_dir = temp_dir.path().join("forge");



            fs::create_dir_all(&forge_dir).unwrap();



            



            // Initially not running



            assert!(!verify_furnace_running_in_dir(temp_dir.path()));



            



            // Mock the "furnace" command using a shell command that creates the lock file



            #[cfg(unix)]



            let mut cmd = std::process::Command::new("sh");



            #[cfg(unix)]



            cmd.arg("-c").arg("touch forge/furnace.lock");



            



            #[cfg(windows)]



            let mut cmd = std::process::Command::new("cmd");



            #[cfg(windows)]



            cmd.arg("/c").arg("type nul > forge\\furnace.lock");



    



                    ensure_furnace_running_ext(temp_dir.path(), cmd).unwrap();



    



                    



    



                    assert!(verify_furnace_running_in_dir(temp_dir.path()));



    



                }



    



            



    



                #[test]



    



                fn test_ensure_furnace_running_timeout() {



    



                    let temp_dir = tempdir().unwrap();



    



                    let forge_dir = temp_dir.path().join("forge");



    



                    fs::create_dir_all(&forge_dir).unwrap();



    



                    



    



                            // Mock a command that does nothing and stays alive



    



                    



    



                            #[cfg(unix)]



    



                    



    



                            let mut cmd = std::process::Command::new("sleep");



    



                    



    



                            #[cfg(unix)]



    



                    



    



                            cmd.arg("10");



    



                    



    



                            



    



                    



    



                            #[cfg(windows)]



    



                    



    



                            let mut cmd = std::process::Command::new("timeout");



    



                    



    



                            #[cfg(windows)]



    



                    



    



                            cmd.arg("/t").arg("10");



    



                    



    



                    



    



            



    



                    // The current loop is 50 * 50ms = 2.5s.



    



                    // Let's just assert it fails if we don't create the file.



    



                    let result = ensure_furnace_running_ext(temp_dir.path(), cmd);



    



                    assert!(result.is_err());



    



                    assert!(result.unwrap_err().to_string().contains("Timeout"));



    



                }



    



            



    



                #[test]



    



                fn test_ensure_furnace_running_exit_unexpectedly() {



    



                    let temp_dir = tempdir().unwrap();



    



                    let forge_dir = temp_dir.path().join("forge");



    



                    fs::create_dir_all(&forge_dir).unwrap();



    



                    



    



                            // Mock a command that exits immediately without creating the file



    



                    



    



                            #[cfg(unix)]



    



                    



    



                            let cmd = std::process::Command::new("false");



    



                    



    



                    



    



                    



    



                    #[cfg(windows)]



    



                    let mut cmd = std::process::Command::new("cmd");



    



                    #[cfg(windows)]



    



                    cmd.arg("/c").arg("exit 1");



    



            



    



                    let result = ensure_furnace_running_ext(temp_dir.path(), cmd);



    



                    assert!(result.is_err());



    



                    assert!(result.unwrap_err().to_string().contains("exited unexpectedly"));



    



                }



    



            }



    



            



    
