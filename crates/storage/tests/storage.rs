//! Which place is used, and what moving to another takes along and leaves behind.

use std::fs;
use std::path::{Path, PathBuf};

use samrr_storage::{DATA_FOLDER, Homes, NOTE_FILE, Place, Storage, StorageError, write_whole};
use tempfile::{TempDir, tempdir};

/// A computer with a program and a user on it.
struct Computer {
    root: TempDir,
}

impl Computer {
    /// A computer where Samrr was never started.
    fn new() -> Self {
        let computer = Self {
            root: tempdir().unwrap(),
        };
        fs::create_dir(computer.path("app")).unwrap();

        computer
    }

    /// A path on it.
    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    /// The folders of the program and of the user.
    fn homes(&self) -> Homes {
        Homes {
            program: Some(self.path("app")),
            config: Some(self.path("home/config/samrr")),
            cache: Some(self.path("home/cache/samrr")),
        }
    }

    /// What Samrr finds when it is started.
    fn start(&self) -> Storage {
        Storage::open(self.homes())
    }

    /// Every file on it, by its path.
    fn files(&self) -> Vec<String> {
        let mut files = Vec::new();
        let mut folders = vec![self.root.path().to_owned()];

        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();

                if path.is_dir() {
                    folders.push(path);
                } else {
                    let relative = path.strip_prefix(self.root.path()).unwrap();
                    files.push(relative.to_str().unwrap().replace('\\', "/"));
                }
            }
        }

        files.sort();
        files
    }
}

/// Save settings and two pictures, as Samrr would.
fn save(storage: &Storage) {
    fs::write(storage.settings(), "settings").unwrap();
    fs::create_dir_all(storage.pictures()).unwrap();
    fs::write(storage.pictures().join("a.jpg"), "a").unwrap();
    fs::write(storage.pictures().join("b.jpg"), "b").unwrap();
}

/// The name of the file that is written to try a folder. Something that has it already, and does
/// not go, is as if nothing could be written there.
fn probe() -> String {
    format!(".samrr-probe-{}", std::process::id())
}

/// What a file says.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn everything_is_beside_the_program_at_first() {
    let computer = Computer::new();
    let storage = computer.start();
    save(&storage);

    assert_eq!(*storage.place(), Place::Program);
    assert_eq!(storage.problem(), None);
    assert_eq!(storage.folder(), computer.path("app").join(DATA_FOLDER));
    assert_eq!(
        computer.files(),
        [
            "app/samrr-data/pictures/a.jpg",
            "app/samrr-data/pictures/b.jpg",
            "app/samrr-data/settings.json",
        ],
    );
}

#[test]
fn the_folder_of_the_program_can_be_taken_elsewhere() {
    let computer = Computer::new();
    save(&computer.start());
    fs::rename(computer.path("app"), computer.path("stick")).unwrap();

    let homes = Homes {
        program: Some(computer.path("stick")),
        ..computer.homes()
    };

    assert_eq!(read(&Storage::open(homes).settings()), "settings");
}

#[test]
fn moves_to_the_profile_and_back_with_nothing_left_behind() {
    let computer = Computer::new();
    let beside = computer.start();
    save(&beside);

    let profile = beside.move_to(Place::Profile).unwrap();

    assert_eq!(
        computer.files(),
        [
            "app/samrr-location.json",
            "home/cache/samrr/pictures/a.jpg",
            "home/cache/samrr/pictures/b.jpg",
            "home/config/samrr/settings.json",
        ],
    );
    assert!(!computer.path("app").join(DATA_FOLDER).exists());
    assert_eq!(computer.start(), profile);

    let back = profile.move_to(Place::Program).unwrap();

    assert_eq!(back, beside);
    assert_eq!(computer.start(), beside);
    assert_eq!(
        computer.files(),
        [
            "app/samrr-data/pictures/a.jpg",
            "app/samrr-data/pictures/b.jpg",
            "app/samrr-data/settings.json",
        ],
    );
    assert!(!computer.path("home/config/samrr").exists());
    assert!(!computer.path("home/cache/samrr").exists());
}

#[test]
fn moves_to_a_folder_without_mixing_with_what_is_in_it() {
    let computer = Computer::new();
    let chosen = computer.path("stuff");
    fs::create_dir(&chosen).unwrap();
    fs::write(chosen.join("settings.json"), "of something else").unwrap();
    let beside = computer.start();
    save(&beside);

    let storage = beside.move_to(Place::Folder(chosen.clone())).unwrap();

    assert_eq!(storage.folder(), chosen.join(DATA_FOLDER));
    assert_eq!(read(&storage.settings()), "settings");
    assert_eq!(read(&chosen.join("settings.json")), "of something else");
    assert_eq!(computer.start(), storage);

    // Choosing the folder Samrr made, and not the one it is in, comes to the same.
    let again = storage
        .move_to(Place::Folder(chosen.join(DATA_FOLDER)))
        .unwrap();

    assert_eq!(again.folder(), storage.folder());
    assert_eq!(read(&again.settings()), "settings");
    assert!(again.pictures().join("a.jpg").exists());
}

#[test]
fn what_is_in_use_wins_over_what_an_earlier_time_left() {
    let computer = Computer::new();
    let chosen = computer.path("stuff");
    let old = chosen.join(DATA_FOLDER);
    fs::create_dir_all(old.join("pictures")).unwrap();
    fs::write(old.join("settings.json"), "old").unwrap();
    fs::write(old.join("pictures/a.jpg"), "a").unwrap();
    let beside = computer.start();
    save(&beside);

    let storage = beside.move_to(Place::Folder(chosen)).unwrap();

    assert_eq!(read(&storage.settings()), "settings");
    assert_eq!(fs::read_dir(storage.pictures()).unwrap().count(), 2);
    assert!(!beside.pictures().exists());
}

#[test]
fn a_folder_that_is_gone_is_made_up_for_and_not_forgotten() {
    let computer = Computer::new();
    let chosen = computer.path("stick");
    fs::create_dir(&chosen).unwrap();
    let storage = computer
        .start()
        .move_to(Place::Folder(chosen.clone()))
        .unwrap();
    save(&storage);
    fs::rename(&chosen, computer.path("unplugged")).unwrap();

    let without = computer.start();

    assert_eq!(*without.place(), Place::Folder(chosen.clone()));
    assert_eq!(
        without.problem(),
        Some(&StorageError::Missing {
            folder: chosen.clone()
        })
    );
    assert_eq!(without.folder(), computer.path("home/config/samrr"));
    assert!(!chosen.exists());

    fs::rename(computer.path("unplugged"), &chosen).unwrap();

    assert_eq!(computer.start(), storage);
}

#[test]
fn a_place_that_cannot_be_used_changes_nothing() {
    let computer = Computer::new();
    let beside = computer.start();
    save(&beside);
    let before = computer.files();
    let file = computer.path("app/samrr-data/settings.json");
    let gone = computer.path("gone");

    assert_eq!(
        beside.move_to(Place::Folder(gone.clone())),
        Err(StorageError::Missing { folder: gone }),
    );
    assert!(beside.move_to(Place::Folder(file)).is_err());
    assert_eq!(computer.files(), before);
}

#[test]
fn a_program_that_cannot_write_beside_itself_uses_the_profile() {
    let computer = Computer::new();
    // A file in place of the folder stops writing for every user, the one of the tests too.
    let homes = Homes {
        program: Some(computer.path("sealed")),
        ..computer.homes()
    };
    fs::write(computer.path("sealed"), "").unwrap();
    let chosen = computer.path("stuff");
    fs::create_dir(&chosen).unwrap();

    let storage = Storage::open(homes.clone());

    assert_eq!(*storage.place(), Place::Program);
    assert!(matches!(
        storage.problem(),
        Some(StorageError::NotWritable { .. })
    ));
    assert_eq!(storage.folder(), computer.path("home/config/samrr"));

    // The choice is remembered in the profile, as it cannot be beside the program.
    let moved = storage.move_to(Place::Folder(chosen)).unwrap();

    assert_eq!(Storage::open(homes), moved);
}

#[test]
fn a_choice_made_for_a_sealed_program_does_not_lead_another_away() {
    let computer = Computer::new();
    let config = computer.path("home/config/samrr");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("location.json"), r#""profile""#).unwrap();

    assert_eq!(*computer.start().place(), Place::Program);
}

#[test]
fn a_note_that_makes_no_sense_is_no_choice() {
    let computer = Computer::new();
    fs::write(computer.path("app").join(NOTE_FILE), "{ what").unwrap();

    assert_eq!(*computer.start().place(), Place::Program);
}

#[test]
fn choosing_what_is_chosen_already_changes_nothing() {
    let computer = Computer::new();
    let beside = computer.start();
    save(&beside);
    let before = computer.files();

    assert_eq!(beside.move_to(Place::Program), Ok(beside.clone()));
    assert_eq!(computer.files(), before);
}

#[test]
fn there_is_somewhere_even_when_the_system_knows_nowhere() {
    let storage = Storage::open(Homes::default());

    assert_eq!(storage.problem(), Some(&StorageError::Unknown));
    assert!(storage.folder().starts_with(std::env::temp_dir()));
}

#[test]
fn this_program_is_beside_itself() {
    let program = std::env::current_exe().unwrap();

    assert_eq!(
        Homes::of_this_program().program.as_deref(),
        program.parent()
    );
}

#[test]
fn an_app_of_a_mac_keeps_nothing_inside_itself() {
    let beside = |file: &str| Homes::beside(Path::new(file));

    assert_eq!(
        beside("/stick/Samrr.app/Contents/MacOS/samrr"),
        Some(PathBuf::from("/stick")),
    );

    // Anything else is where it is, a program that is only named like it too.
    assert_eq!(beside("/stick/samrr"), Some(PathBuf::from("/stick")));
    assert_eq!(
        beside("/stick/Contents/MacOS/samrr"),
        Some(PathBuf::from("/stick/Contents/MacOS")),
    );
}

#[test]
fn says_when_the_settings_do_not_go_along() {
    let computer = Computer::new();
    let beside = computer.start();
    save(&beside);
    let before = computer.files();

    // Something with the name of the settings is where they are to go.
    let chosen = computer.path("stuff");
    fs::create_dir_all(chosen.join(DATA_FOLDER).join("settings.json")).unwrap();

    assert!(matches!(
        beside.move_to(Place::Folder(chosen)),
        Err(StorageError::NotWritable { .. }),
    ));
    assert_eq!(computer.files(), before);
    assert_eq!(*computer.start().place(), Place::Program);
}

#[test]
fn says_when_the_choice_cannot_be_written_down() {
    let computer = Computer::new();
    let beside = computer.start();
    fs::create_dir(computer.path("app").join(NOTE_FILE)).unwrap();

    assert!(matches!(
        beside.move_to(Place::Profile),
        Err(StorageError::NotNoted { .. }),
    ));
}

#[test]
fn nothing_is_chosen_where_there_is_nowhere_to_write_it_down() {
    let computer = Computer::new();
    let chosen = computer.path("stuff");
    fs::create_dir(&chosen).unwrap();

    let error = Storage::open(Homes::default())
        .move_to(Place::Folder(chosen))
        .unwrap_err();

    assert_eq!(
        error,
        StorageError::NotNoted {
            reason: "there is no folder for it".to_owned(),
        },
    );
}

// Two folders that are surely on two disks are only known on Linux, where one is the memory.
#[cfg(target_os = "linux")]
#[test]
fn takes_the_pictures_along_to_another_disk() {
    let computer = Computer::new();
    let memory = tempfile::tempdir_in("/dev/shm").unwrap();
    let beside = computer.start();
    save(&beside);

    let moved = beside
        .move_to(Place::Folder(memory.path().to_owned()))
        .unwrap();

    assert_eq!(read(&moved.pictures().join("a.jpg")), "a");
    assert_eq!(read(&moved.settings()), "settings");
    assert!(!beside.pictures().exists());
}

#[cfg(target_os = "linux")]
#[test]
fn a_picture_that_does_not_go_along_stays_where_it_was() {
    let computer = Computer::new();
    let memory = tempfile::tempdir_in("/dev/shm").unwrap();
    let beside = computer.start();
    save(&beside);
    // It is brought under another name first, and here nothing can have that one.
    let pictures = memory.path().join(DATA_FOLDER).join("pictures");
    fs::create_dir_all(pictures.join(".a.jpg.samrr-part")).unwrap();

    let moved = beside
        .move_to(Place::Folder(memory.path().to_owned()))
        .unwrap();

    assert_eq!(read(&beside.pictures().join("a.jpg")), "a");
    assert!(!moved.pictures().join("a.jpg").exists());
    assert_eq!(read(&moved.pictures().join("b.jpg")), "b");
}

#[test]
fn a_folder_that_is_there_is_not_yet_one_that_can_be_written() {
    let computer = Computer::new();
    // What is written to try it is in the way of itself, as if nothing could be.
    fs::create_dir_all(computer.path("app/samrr-data").join(probe())).unwrap();

    let storage = computer.start();

    assert!(matches!(
        storage.problem(),
        Some(StorageError::NotWritable { .. })
    ));
    assert_eq!(storage.folder(), computer.path("home/config/samrr"));
}

#[test]
fn a_picture_that_is_there_already_is_kept() {
    let computer = Computer::new();
    let beside = computer.start();
    save(&beside);
    let kept = computer.path("home/cache/samrr/pictures/a.jpg");
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(&kept, "there first").unwrap();

    let moved = beside.move_to(Place::Profile).unwrap();

    assert_eq!(read(&kept), "there first");
    assert_eq!(read(&moved.pictures().join("b.jpg")), "b");
    assert!(!beside.pictures().exists());
}

#[test]
fn says_when_an_earlier_choice_cannot_be_taken_back() {
    let computer = Computer::new();
    let moved = computer.start().move_to(Place::Profile).unwrap();
    let note = computer.path("app").join(NOTE_FILE);
    fs::remove_file(&note).unwrap();
    fs::create_dir(&note).unwrap();

    assert!(matches!(
        moved.move_to(Place::Program),
        Err(StorageError::NotNoted { .. })
    ));
}

#[cfg(unix)]
#[test]
fn the_same_folder_by_another_path_loses_nothing() {
    let computer = Computer::new();
    let beside = computer.start();
    save(&beside);
    let link = computer.path("link");
    std::os::unix::fs::symlink(computer.path("app"), &link).unwrap();

    let moved = beside.move_to(Place::Folder(link)).unwrap();

    assert_eq!(read(&moved.settings()), "settings");
    assert_eq!(read(&moved.pictures().join("a.jpg")), "a");
    assert_eq!(read(&moved.pictures().join("b.jpg")), "b");
}

#[test]
fn a_file_stays_as_it_was_when_the_new_one_cannot_be_written() {
    let computer = Computer::new();
    let file = computer.path("app/note.json");
    write_whole(&file, b"first").unwrap();
    assert_eq!(read(&file), "first");

    // It is written under another name first, and here nothing can have that one.
    fs::create_dir(computer.path("app/.note.json.samrr-part")).unwrap();
    assert!(write_whole(&file, b"second").is_err());
    assert_eq!(read(&file), "first");

    fs::remove_dir(computer.path("app/.note.json.samrr-part")).unwrap();
    write_whole(&file, b"second").unwrap();
    assert_eq!(read(&file), "second");
    assert_eq!(computer.files(), ["app/note.json"]);
}

#[test]
fn a_choice_that_the_next_start_would_not_find_is_not_made() {
    let computer = Computer::new();
    let [first, second] = ["first", "second"].map(|name| computer.path(name));
    fs::create_dir(&first).unwrap();
    fs::create_dir(&second).unwrap();
    save(&computer.start().move_to(Place::Folder(first)).unwrap());

    // From here on nothing can be written beside the program, where the first choice is.
    fs::create_dir(computer.path("app").join(probe())).unwrap();
    let storage = computer.start();
    assert!(matches!(
        storage.move_to(Place::Folder(second)),
        Err(StorageError::NotNoted { .. })
    ));

    assert_eq!(computer.start(), storage);
    assert_eq!(read(&storage.settings()), "settings");
}

#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_link_that_somebody_left() {
    let computer = Computer::new();
    let elsewhere = computer.path("elsewhere");
    fs::write(&elsewhere, "not ours").unwrap();
    std::os::unix::fs::symlink(&elsewhere, computer.path("app/.note.json.samrr-part")).unwrap();

    std::os::unix::fs::symlink(&elsewhere, computer.path("app").join(probe())).unwrap();

    write_whole(&computer.path("app/note.json"), b"ours").unwrap();
    assert_eq!(computer.start().problem(), None);
    computer.start().move_to(Place::Profile).unwrap();

    assert_eq!(read(&elsewhere), "not ours");
    assert_eq!(read(&computer.path("app/note.json")), "ours");
}

#[cfg(unix)]
#[test]
fn nothing_is_taken_along_through_a_link_that_somebody_left() {
    use std::os::unix::fs::symlink;

    let computer = Computer::new();
    let [shared, private] = ["shared", "private"].map(|name| computer.path(name));
    fs::create_dir(&shared).unwrap();
    fs::create_dir(&private).unwrap();
    fs::write(private.join("key"), "secret").unwrap();
    let there = computer.start().move_to(Place::Folder(shared)).unwrap();
    let nothing_moved = |moved: &Storage| {
        assert_eq!(read(&private.join("key")), "secret");
        assert!(!moved.pictures().join("key").exists());
        assert!(!moved.settings().exists());
    };

    // A link among the pictures, and one in place of the settings.
    fs::create_dir_all(there.pictures()).unwrap();
    symlink(private.join("key"), there.pictures().join("key")).unwrap();
    symlink(private.join("key"), there.settings()).unwrap();
    let moved = there.move_to(Place::Profile).unwrap();
    nothing_moved(&moved);

    // One in place of all the pictures.
    fs::remove_dir_all(there.pictures()).unwrap();
    symlink(&private, there.pictures()).unwrap();
    nothing_moved(&there.move_to(Place::Profile).unwrap());

    // One in place of the whole folder.
    fs::create_dir(private.join("pictures")).unwrap();
    fs::write(private.join("pictures/mine"), "mine").unwrap();
    fs::remove_file(there.pictures()).unwrap();
    fs::remove_dir(there.folder()).unwrap();
    symlink(&private, there.folder()).unwrap();
    nothing_moved(&there.move_to(Place::Profile).unwrap());
    assert_eq!(read(&private.join("pictures/mine")), "mine");
}

#[test]
fn the_history_goes_along_and_joins_the_one_that_is_there() {
    let computer = Computer::new();
    let storage = Storage::open(computer.homes());
    fs::write(storage.history(), "new\n").unwrap();

    let profile = storage.move_to(Place::Profile).unwrap();
    assert_eq!(read(&profile.history()), "\nnew\n");
    assert!(!storage.history().exists());

    // Another copy of Samrr left one where this one goes back to.
    fs::create_dir_all(storage.folder()).unwrap();
    fs::write(storage.history(), "old\n").unwrap();
    let back = profile.move_to(Place::Program).unwrap();
    assert_eq!(read(&back.history()), "old\n\n\nnew\n");
    assert!(!profile.history().exists());
}

#[test]
fn says_when_the_history_does_not_go_along() {
    let computer = Computer::new();
    let storage = Storage::open(computer.homes());
    fs::write(storage.history(), "new\n").unwrap();

    // Something with its name is where it is to go.
    let chosen = computer.path("chosen");
    fs::create_dir_all(chosen.join(DATA_FOLDER).join("history.jsonl")).unwrap();

    assert!(matches!(
        storage.move_to(Place::Folder(chosen)),
        Err(StorageError::NotWritable { .. })
    ));
    assert_eq!(read(&storage.history()), "new\n");
}
