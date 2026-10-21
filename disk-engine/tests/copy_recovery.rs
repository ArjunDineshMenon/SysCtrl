mod common;
use std::fs;
use sysctrl_disk_engine::{
    run_move, run_move_with_checkpoint, Checkpoint, CopyPaths, EngineError, MoveSpec, SafeImage,
};

fn fixture() -> (tempfile::TempDir, CopyPaths, Vec<u8>) {
    let dir = common::tempdir().unwrap();
    let bytes: Vec<u8> = (0..12347)
        .map(|i| ((i * 37 + i / 251) % 256) as u8)
        .collect();
    let paths = CopyPaths {
        image: dir.path().join("disk.img"),
        journal: dir.path().join("move.journal"),
        scratch: dir.path().join("move.scratch"),
    };
    fs::write(&paths.image, &bytes).unwrap();
    (dir, paths, bytes)
}
fn expected(bytes: &[u8], spec: &MoveSpec) -> Vec<u8> {
    let mut result = bytes.to_vec();
    result.copy_within(
        spec.source_offset as usize..(spec.source_offset + spec.length) as usize,
        spec.target_offset as usize,
    );
    result
}
#[test]
fn preallocated_scratch_is_bound_to_one_move_and_survives_resume() {
    let (_dir, paths, bytes) = fixture();
    let spec = MoveSpec {
        source_offset: 99,
        target_offset: 133,
        length: 3333,
        chunk_size: 1024,
    };
    sysctrl_disk_engine::copy::reserve_scratch(&paths.scratch, &spec).unwrap();
    assert_eq!(fs::metadata(&paths.scratch).unwrap().len(), 4096);
    assert!(run_move_with_checkpoint(
        &paths,
        &spec,
        |at| if at == Checkpoint::DestinationWritten {
            Err(EngineError::Interrupted(
                "reserved scratch interruption".into(),
            ))
        } else {
            Ok(())
        }
    )
    .is_err());
    assert!(run_move(&paths, &spec).unwrap().verified);
    assert_eq!(fs::read(&paths.image).unwrap(), expected(&bytes, &spec));
    let (_dir, paths, bytes) = fixture();
    sysctrl_disk_engine::copy::reserve_scratch(&paths.scratch, &spec).unwrap();
    let different = MoveSpec {
        target_offset: 134,
        ..spec
    };
    assert!(run_move(&paths, &different).is_err());
    assert_eq!(fs::read(&paths.image).unwrap(), bytes);
}

#[test]
fn moves_match_memmove_including_overlap_and_partial_last_chunk() {
    for (source_offset, target_offset) in [(99, 133), (133, 99), (900, 8200), (8200, 900)] {
        let (_dir, paths, bytes) = fixture();
        let spec = MoveSpec {
            source_offset,
            target_offset,
            length: 3333,
            chunk_size: 1024,
        };
        let report = run_move(&paths, &spec).unwrap();
        assert!(report.verified);
        assert_eq!(report.completed_bytes, spec.length);
        assert_eq!(fs::read(&paths.image).unwrap(), expected(&bytes, &spec));
        assert!(run_move(&paths, &spec).unwrap().resumed);
        assert_eq!(fs::read(&paths.image).unwrap(), expected(&bytes, &spec));
    }
}

#[test]
fn resumes_after_every_durable_checkpoint_in_both_directions() {
    // One initial checkpoint and seven callbacks for each of four chunks.
    for (source_offset, target_offset) in [(100, 173), (173, 100)] {
        for stop in 1..=29 {
            let (_dir, paths, bytes) = fixture();
            let spec = MoveSpec {
                source_offset,
                target_offset,
                length: 3333,
                chunk_size: 1024,
            };
            let mut count = 0;
            let failure = run_move_with_checkpoint(&paths, &spec, |_| {
                count += 1;
                if count == stop {
                    Err(EngineError::Interrupted("simulated process exit".into()))
                } else {
                    Ok(())
                }
            });
            assert!(failure.is_err(), "checkpoint {stop}");
            assert!(
                run_move(&paths, &spec).unwrap().verified,
                "checkpoint {stop}"
            );
            assert_eq!(
                fs::read(&paths.image).unwrap(),
                expected(&bytes, &spec),
                "checkpoint {stop}"
            );
        }
    }
}

fn interrupt_staged(paths: &CopyPaths, spec: &MoveSpec) {
    assert!(run_move_with_checkpoint(paths, spec, |at| {
        if at == Checkpoint::StageJournalSynced {
            Err(EngineError::Interrupted("stop".into()))
        } else {
            Ok(())
        }
    })
    .is_err());
}

#[test]
fn resumes_a_torn_destination_write_from_durable_source() {
    let (_dir, paths, bytes) = fixture();
    let spec = MoveSpec {
        source_offset: 100,
        target_offset: 131,
        length: 3333,
        chunk_size: 1024,
    };
    interrupt_staged(&paths, &spec);
    let mut torn = bytes.clone();
    let destination = (spec.target_offset + spec.length - 1024) as usize;
    torn[destination..destination + 437].fill(0x87);
    fs::write(&paths.image, &torn).unwrap();
    run_move(&paths, &spec).unwrap();
    assert_eq!(fs::read(&paths.image).unwrap(), expected(&bytes, &spec));
}

#[test]
fn refuses_stale_content_and_corrupt_scratch_without_writing() {
    for scratch in [false, true] {
        let (_dir, paths, _) = fixture();
        let spec = MoveSpec {
            source_offset: 100,
            target_offset: 200,
            length: 3000,
            chunk_size: 1024,
        };
        interrupt_staged(&paths, &spec);
        let path = if scratch {
            &paths.scratch
        } else {
            &paths.image
        };
        let mut changed = fs::read(path).unwrap();
        changed[0] ^= 1;
        fs::write(path, changed).unwrap();
        let before = fs::read(&paths.image).unwrap();
        assert!(run_move(&paths, &spec).is_err());
        assert_eq!(fs::read(&paths.image).unwrap(), before);
    }
}

#[test]
fn recovers_torn_commit_record_using_previous_staged_record() {
    let (_dir, paths, bytes) = fixture();
    let spec = MoveSpec {
        source_offset: 100,
        target_offset: 173,
        length: 3333,
        chunk_size: 1024,
    };
    assert!(run_move_with_checkpoint(&paths, &spec, |at| {
        if at == Checkpoint::CommitJournalSynced {
            Err(EngineError::Interrupted("stop".into()))
        } else {
            Ok(())
        }
    })
    .is_err());
    // Sequence 2 committed to slot 0. Damage it, leaving sequence 1/staged intact.
    let mut journal = fs::read(&paths.journal).unwrap();
    journal[..512].fill(0);
    fs::write(&paths.journal, journal).unwrap();
    run_move(&paths, &spec).unwrap();
    assert_eq!(fs::read(&paths.image).unwrap(), expected(&bytes, &spec));
}

#[test]
fn rejects_invalid_ranges_aliases_and_concurrent_access() {
    let (_dir, paths, bytes) = fixture();
    for spec in [
        MoveSpec {
            source_offset: u64::MAX,
            target_offset: 1,
            length: 2,
            chunk_size: 1,
        },
        MoveSpec {
            source_offset: 0,
            target_offset: 1,
            length: 12347,
            chunk_size: 1,
        },
        MoveSpec {
            source_offset: 0,
            target_offset: 1,
            length: 2,
            chunk_size: 0,
        },
    ] {
        assert!(run_move(&paths, &spec).is_err());
    }
    let spec = MoveSpec {
        source_offset: 100,
        target_offset: 200,
        length: 3000,
        chunk_size: 1024,
    };
    let mut alias = paths.clone();
    alias.scratch = paths.image.clone();
    assert!(run_move(&alias, &spec).is_err());
    let held = SafeImage::open(&paths.image).unwrap();
    assert!(run_move(&paths, &spec).is_err());
    drop(held);
    assert_eq!(fs::read(&paths.image).unwrap(), bytes);
}

#[test]
fn rejects_changed_request_and_both_corrupt_journal_slots() {
    let (_dir, paths, _) = fixture();
    let spec = MoveSpec {
        source_offset: 100,
        target_offset: 200,
        length: 3000,
        chunk_size: 1024,
    };
    interrupt_staged(&paths, &spec);
    let before = fs::read(&paths.image).unwrap();
    let changed = MoveSpec {
        target_offset: 201,
        ..spec.clone()
    };
    assert!(run_move(&paths, &changed).is_err());
    fs::write(&paths.journal, vec![0; 65536]).unwrap();
    assert!(run_move(&paths, &spec).is_err());
    assert_eq!(fs::read(&paths.image).unwrap(), before);
}

#[test]
fn rejects_hardlinked_image_and_sidecars() {
    let (dir, paths, _) = fixture();
    fs::hard_link(&paths.image, dir.path().join("alias.img")).unwrap();
    assert!(SafeImage::open(&paths.image).is_err());
    assert!(SafeImage::open("\\\\.\\PhysicalDrive0").is_err());
}
