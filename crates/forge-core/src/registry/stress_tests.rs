use crate::registry::*;
use crate::transaction::AtomicTransaction;
use std::sync::{Arc, Barrier};
use std::thread;
use tempfile::NamedTempFile;

#[test]
fn test_registry_stress_concurrency() {
    let file = NamedTempFile::new().unwrap();
    let manifest = Manifest {
        project: "StressTest".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    write_manifest(file.path(), &manifest).unwrap();

    let num_threads = 20;
    let iterations = 50;
    let barrier = Arc::new(Barrier::new(num_threads));
    let path = file.path().to_path_buf();

    let mut handles = vec![];
    for i in 0..num_threads {
        let b = barrier.clone();
        let p = path.clone();
        handles.push(thread::spawn(move || {
            b.wait();
            for j in 0..iterations {
                let tx = AtomicTransaction::new(&p);
                tx.execute(|m: &mut Manifest| {
                    m.version = format!("{}-{}", i, j);
                    Ok(())
                })
                .unwrap();
            }
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let final_manifest = read_manifest(file.path()).unwrap();
    assert!(final_manifest.project == "StressTest");
}
