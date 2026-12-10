//! Settings › Library: music folders, stages, Health, import, stems and
//! the import wizard.

use super::*;

impl Prefs {
    /// The + or − under a list of folders, or a folder's reveal arrow. The
    /// + opens the folder picker under the id the picked folder is handled by.
    pub(super) fn folder_list_pressed(&mut self, id: &str) -> bool {
        let Some((list, what)) = id.split_once('#') else {
            return false;
        };
        if let Some(path) = what.strip_prefix("reveal:") {
            crate::files::reveal(Path::new(path));
            return true;
        }
        let remove = what
            .strip_prefix("remove:")
            .and_then(|i| i.parse::<usize>().ok());
        if what != "add" && remove.is_none() {
            return false;
        }
        let single = [
            settings::ALBUMS_FOLDER,
            settings::MIXED_SETS_FOLDER,
            settings::STAGE_TRIAGE,
            settings::STAGE_COLLECTION,
        ];
        if list.starts_with("import_database:") {
            match remove {
                None => {
                    self.pressed(list);
                }
                Some(_) => {
                    settings::set(list, json!(""));
                    self.refresh();
                }
            }
            return true;
        }
        if list == backup::FOLDER_KEY {
            if remove.is_some() {
                // Back to the default folder.
                settings::set(list, json!(""));
                self.refresh();
            } else {
                choose(
                    list,
                    "Choose where to keep backups",
                    true,
                    self.chosen_tx.clone(),
                );
            }
            return true;
        }
        if list == crate::now_playing::FOLDER {
            if remove.is_some() {
                // Back to the default folder.
                settings::set(list, json!(""));
                crate::now_playing::settings_changed();
                self.refresh();
            } else {
                choose(
                    list,
                    "Choose where to keep the now-playing files",
                    true,
                    self.chosen_tx.clone(),
                );
            }
            return true;
        }
        match (list, remove) {
            (MUSIC_FOLDERS_LIST, None) => self.pressed("music_folder_add"),
            (MUSIC_FOLDERS_LIST, Some(i)) => self.pressed(&format!("music_folder_remove:{i}")),
            (settings::STAGE_INBOX, None) => self.pressed("stage_inbox_add"),
            (settings::STAGE_INBOX, Some(i)) => self.pressed(&format!("stage_inbox_remove:{i}")),
            (PLUGIN_FOLDERS_LIST, None) => self.pressed("audio_plugin_folder_add"),
            (PLUGIN_FOLDERS_LIST, Some(i)) => {
                self.pressed(&format!("audio_plugin_folder_remove:{i}"))
            }
            (list, None) if single.contains(&list) => self.pressed(list),
            (list, Some(_)) if single.contains(&list) => {
                settings::set(list, json!(""));
                if list == settings::STAGE_TRIAGE || list == settings::STAGE_COLLECTION {
                    self.stages_changed();
                } else {
                    self.recorder.configure(settings::recording());
                    self.music_folders_changed();
                }
            }
            _ => return false,
        }
        true
    }

    /// A music folder was added or removed: the library is updated, which
    /// brings in what is there and finds what is now outside.
    pub(super) fn music_folders_changed(&mut self) {
        (self.rescan)();
        crate::storage::forget();
        // Plugins are told the music folders with their settings.
        for plugin in &mut self.plugins {
            let id = plugin.manifest().id;
            plugin.configure(&settings::plugin_config(id));
            (self.plugin_changed)(id);
        }
        self.library_note = "Updating… new tracks appear in your library as they are found.".into();
        self.refresh();
    }

    /// The stage folders changed: the library is updated, which finds what
    /// is in them and gives tracks their stage.
    pub(super) fn stages_changed(&mut self) {
        (self.rescan)();
        self.library_note = "Updating… tracks in the stage folders get their stage.".into();
        self.refresh();
    }

    /// Settings › Library: the music folders, as a list with + and −.
    pub(super) fn music_folder_items(&self) -> Vec<PrefItem> {
        let env = std::env::var_os("OPENDJ_MUSIC").is_some();
        vec![folder_list(
            MUSIC_FOLDERS_LIST,
            "Music folders",
            if env {
                "Set by OPENDJ_MUSIC for now."
            } else {
                ""
            },
            &settings::music_folders(),
            false,
            env,
        )]
    }

    /// Settings › Library › Stages: the inbox folders, the triage and
    /// collection folders, and what happens to files between them.
    pub(super) fn stage_items(&self) -> Vec<PrefItem> {
        let folders = settings::stage_folders();
        let mut items = vec![item("", HEADING, "Stages", "")];
        items.push(PrefItem {
            chosen: STAGE_ICON_INBOX,
            ..folder_list(
                settings::STAGE_INBOX,
                "Inbox",
                "Stages follow a track from new to ready to play. New music lands in the Inbox, \
                 you prepare it in In Prep (tags, cover, rating, tempo and key), and it ends up \
                 in Play Ready.",
                &folders.inbox,
                true,
                false,
            )
        });
        items.push(PrefItem {
            chosen: STAGE_ICON_PREP,
            ..folder_list(
                settings::STAGE_TRIAGE,
                "In Prep",
                "Its subfolders are prep crates.",
                &folders.triage.into_iter().collect::<Vec<_>>(),
                true,
                false,
            )
        });
        items.push(PrefItem {
            chosen: STAGE_ICON_READY,
            ..folder_list(
                settings::STAGE_COLLECTION,
                "Play Ready",
                "",
                &folders.collection.into_iter().collect::<Vec<_>>(),
                true,
                false,
            )
        });
        items.push(switch(
            settings::MOVE_FILES,
            "Move files",
            "Allow openDJ to move files between stage folders.",
            settings::move_files(),
        ));
        items.push(switch(
            settings::RENAME_TO_TRIAGE,
            "Rename files",
            "Allow openDJ to rename files when moving them to the In Prep folder.",
            settings::rename_to_triage(),
        ));
        // With the Prep layout (v0.6).
        if crate::PREP_OFFERED {
            items.push(item("", HEADING, "PREP CHECKLIST", ""));
            items.push(item(
                "",
                NOTE,
                "",
                "What makes a track ready, in the Prep layout's Checklist tab. Play Ready lights up \
                 when every line is ticked. The app ticks these itself when the track has them:",
            ));
            for (key, name) in settings::PREP_APP_LINES {
                items.push(PrefItem {
                    on: settings::flag(&settings::prep_check_key(key), true),
                    ..item(&settings::prep_check_key(key), TICK, name, "")
                });
            }
            items.push(item(
                "",
                NOTE,
                "",
                "Your own lines, ticked by hand (Option+1–9 in Prep). Clear a line to take it away.",
            ));
            for (i, line) in settings::prep_lines_typed().iter().enumerate() {
                items.push(PrefItem {
                    value: line.as_str().into(),
                    on: false,
                    ..item(
                        &format!("prep_line:{i}"),
                        TEXT,
                        &format!("Line {}", i + 1),
                        "",
                    )
                });
            }
            items.push(PrefItem {
                action: "Add a line".into(),
                ..item(
                    "prep_line_add",
                    BUTTON,
                    "",
                    "Such as \"Vocals checked\" or \"Intro is clean\".",
                )
            });
        }
        items
    }

    /// Settings › Library › Health: looking tracks up online, and what
    /// Library Health's clean-up looks for.
    pub(super) fn health_items(&self, searching: bool) -> Vec<PrefItem> {
        let mut items = vec![
            item("cover_art", HEADING, "ONLINE LOOKUP", ""),
            PrefItem {
                value: settings::discogs_token().into(),
                on: true,
                ..item(
                    "discogs_token",
                    TEXT,
                    "Discogs token",
                    "Adds Discogs to cover search and Look up online. Make one on \
                     discogs.com under Settings › Developers.",
                )
            },
            PrefItem {
                value: settings::acoustid_key().into(),
                on: true,
                ..item(
                    "acoustid_key",
                    TEXT,
                    "AcoustID key",
                    "Recognizes tracks by their sound. A free key from acoustid.org under \
                     My applications.",
                )
            },
        ];
        if !crate::edition::LITE {
            items.push(switch(
                crate::lrclib::ENABLED,
                "Find lyrics online",
                "Find in the Lyrics tab looks the track up on LRCLIB, a free lyrics \
                 database, and saves what you pick as an .lrc file beside it. Sends only \
                 the track's names and length.",
                crate::lrclib::enabled(),
            ));
        }
        if crate::lrclib::enabled() {
            items.push(switch(
                crate::lrclib::ON_ANALYZE,
                "Find lyrics when analyzing",
                "Analyze also saves the closest lyrics LRCLIB has for each track that has \
                 none. Pick others with Find in the Lyrics tab.",
                crate::lrclib::on_analyze(),
            ));
        }
        items.push(PrefItem {
            action: if self.cleanup_open { "open" } else { "closed" }.into(),
            ..item(CLEANUP_FOLD, HEADING, "CLEAN-UP", "")
        });
        if !self.cleanup_open && !searching {
            return items;
        }
        items.push(item(
            "",
            NOTE,
            "",
            "What Library Health's \"Junk in names\" looks for. Clean up shows every change before \
             it is made.",
        ));
        for (key, name, about, default) in opendj_library::cleanup::Rules::ALL {
            items.push(switch(key, name, about, settings::flag(key, default)));
        }
        items
    }

    /// Settings › Library: General, Stages, Tags, Health and Import. `tab` None
    /// is every tab, for a search.
    pub(super) fn library_page(&mut self, tab: Option<usize>) -> Vec<PrefItem> {
        let shows = |t: usize| tab.is_none_or(|x| x == t);
        let mut items = Vec::new();
        if shows(0) {
            items.extend(self.library_general());
        }
        if shows(1) {
            items.extend(self.stage_items());
        }
        if shows(2) {
            items.extend(self.tag_items());
        }
        if shows(IMPORT_TAB) {
            items.extend(self.import_items());
        }
        if shows(HEALTH_TAB) {
            items.extend(self.health_items(tab.is_none()));
        }
        if shows(STORAGE_TAB) {
            items.push(self.storage_item());
            items.extend(self.backup_items());
        }
        items
    }

    /// Settings › Library › Import: each DJ app openDJ can bring a library
    /// in from, set-up ones first, with its state and a switch. Clicking
    /// one opens its options under it: its library, a preset, the parts it
    /// has, how it keeps up and who wins. Apps still to come say so.
    pub(super) fn import_items(&self) -> Vec<PrefItem> {
        let mut items = vec![item(
            "",
            NOTE,
            "",
            "Bring in another DJ app's library: its tracks, cues, grids and lists join your \
             library. Choose an app to pick what comes in.",
        )];
        if !self.import_note.is_empty() {
            items.push(item("", NOTE, "", &self.import_note));
        }
        let mut importers = crate::stores::importers();
        // Set up first, then found on this computer, each in the usual order.
        importers.sort_by_key(|i| {
            if settings::import_enabled(i.id()) {
                0
            } else if settings::import_database(i.as_ref()).is_some_and(|d| d.exists()) {
                1
            } else {
                2
            }
        });
        for importer in importers {
            let (id, title) = (importer.id(), importer.title());
            let on = settings::import_enabled(id);
            let found = settings::import_database(importer.as_ref()).is_some_and(|d| d.exists());
            let detail = match (on, settings::import_once(id)) {
                (true, false) => "Keeps in sync",
                (true, true) => "Imported once",
                (false, _) if found => "Found on this computer",
                (false, _) => "Not found",
            };
            let open = self.open_import.as_deref() == Some(id);
            items.push(PrefItem {
                on,
                chosen: i32::from(on),
                chosen2: -1,
                value: title
                    .chars()
                    .next()
                    .map(String::from)
                    .unwrap_or_default()
                    .into(),
                action: if open { "▾" } else { "▸" }.into(),
                ..item(&format!("import_app:{id}"), SOURCE_ROW, title, detail)
            });
            if open {
                items.extend(self.import_rows(importer.as_ref()));
            }
        }
        items.push(item("", HEADING, "COMING SOON", ""));
        for (title, _) in COMING_IMPORTS {
            items.push(PrefItem {
                value: "Coming soon".into(),
                ..item("", BUTTON, &format!("Import from {title}"), "")
            });
        }
        items
    }

    /// Settings › Analysis › Stems: stems on load, the high-quality stems
    /// kept and the models.
    pub(super) fn stems_items(&self) -> Vec<PrefItem> {
        let (count, bytes) = cache::stems_usage();
        let limit = settings::number("stems_cache_gb", DEFAULT_STEMS_CACHE_GB);
        let limits: Vec<String> = STEMS_CACHE_GB
            .iter()
            .map(|&gb| match gb {
                0.0 => "No limit".to_string(),
                gb if gb == DEFAULT_STEMS_CACHE_GB => format!("{gb} GB (default)"),
                gb => format!("{gb} GB"),
            })
            .collect();
        let have = |name: &str| separation::model(name).is_some();
        let state = |name: &str| {
            if have(name) {
                "downloaded"
            } else {
                "downloads when first needed"
            }
        };
        vec![
            item("stems", HEADING, "STEMS", ""),
            switch(
                "stems_on_load",
                "Stems on load",
                "Each track gets quick stems a second or two after it loads, from the cue point, \
                 so the stem pads and knobs work at once. Off saves CPU on older computers; \
                 Prepare High Quality Stems still works.",
                settings::flag("stems_on_load", true),
            ),
            switch(
                "hq_stems_auto",
                "High quality stems",
                "Analyze Track and loading a track also make high quality stems in the \
                 background, a track on a deck first and from where it plays. Off: only \
                 Prepare High Quality Stems makes them. Skipped when only the CPU can run \
                 them, and for mixed sets.",
                settings::flag("hq_stems_auto", true),
            ),
            PrefItem {
                choices: strings(&limits),
                chosen: STEMS_CACHE_GB
                    .iter()
                    .position(|&gb| gb == limit)
                    .unwrap_or(2) as i32,
                ..item(
                    "stems_cache_gb",
                    MENU,
                    "High quality stems kept",
                    &format!(
                        "{count} {} · {}. The stems played longest ago make room for new ones; \
                         Manage under Collection › Storage clears them.",
                        if count == 1 { "track" } else { "tracks" },
                        size(bytes),
                    ),
                )
            },
            item(
                "stem_models",
                NOTE,
                "",
                &format!(
                    "Quick stems model: {}. High quality model: {}.",
                    state(separation::SPLEETER),
                    state(separation::HTDEMUCS),
                ),
            ),
        ]
    }

    /// Settings › Library › General: the music folders, the cache and
    /// cover art.
    pub(super) fn library_general(&self) -> Vec<PrefItem> {
        let mut items = self.music_folder_items();
        items.extend([
            folder_list(
                settings::ALBUMS_FOLDER,
                "Albums",
                "One folder per album, or Artist › Album folders. Albums are in your library \
                 and under Albums in the rail, where they play gapless.",
                &settings::albums_folder().into_iter().collect::<Vec<_>>(),
                true,
                false,
            ),
            folder_list(
                settings::MIXED_SETS_FOLDER,
                "Recordings",
                &format!(
                    "Whole DJ mixes, yours and others'. They stay out of your library and show \
                     under Recordings in the rail. Your recordings are saved in its \
                     \"{}\" folder.",
                    settings::RECORDINGS_SUBFOLDER
                ),
                &settings::mixed_sets_folder()
                    .into_iter()
                    .collect::<Vec<_>>(),
                true,
                false,
            ),
        ]);
        if !self.library_note.is_empty() {
            items.push(item("", NOTE, "", &self.library_note));
        }
        items
    }

    /// What an import that is on shows: where it reads from, which lists
    /// come in, whose tags win, and ways to stop or remove it.
    /// One app's import options, under its row: its library, a preset,
    /// the parts it has and its lists, how it keeps up and who wins, then
    /// Import (or Import again, Stop and Remove once it's on).
    pub(super) fn import_rows(&self, importer: &dyn LibraryImport) -> Vec<PrefItem> {
        let (id, title) = (importer.id(), importer.title());
        let on = settings::import_enabled(id);
        // The library's file, shown by the folder it's in (VirtualDJ's
        // database.xml as "VirtualDJ"); + picks another.
        let db = settings::import_database(importer);
        let mut rows = vec![PrefItem {
            choices: strings(&db.iter().map(|p| library_name(p)).collect::<Vec<_>>()),
            ..folder_list(
                &settings::import_database_key(id),
                &format!("{title} library"),
                importer.missing_hint(),
                &db.into_iter().collect::<Vec<_>>(),
                true,
                false,
            )
        }];
        rows.push(PrefItem {
            choices: strings(&PRESETS.map(|(name, _)| name)),
            chosen: preset_of(importer) as i32,
            ..item(
                &format!("import_preset:{id}"),
                SEGMENTED,
                "Bring in",
                "Tracks and lists leaves cues and grids out. Prep only puts cues, loops and \
                 grids on tracks you already have.",
            )
        });
        rows.push(item("", HEADING, "WHAT COMES IN", ""));
        let parts = settings::import_parts(importer);
        for part in importer.parts() {
            rows.push(switch(
                &settings::import_part_key(id, part),
                part.title(),
                part_detail(part),
                parts.contains(&part),
            ));
        }
        if !importer.list_groups().is_empty() {
            rows.push(PrefItem {
                action: "Choose…".into(),
                ..item(&format!("import_lists:{id}"), BUTTON, "Lists", "")
            });
        }
        // Mixxx has no streamed tracks.
        if id != "mixxx" {
            rows.push(switch(
                &settings::import_wants_streamed_key(id),
                "Add streamed tracks to Wanted",
                "",
                settings::import_wants_streamed(id),
            ));
        }
        rows.push(item("", HEADING, "KEEP IN SYNC", ""));
        rows.push(PrefItem {
            choices: strings(&["Keep in sync", "Import once"]),
            chosen: i32::from(settings::import_once(id)),
            ..item(
                &settings::import_once_key(id),
                SEGMENTED,
                "Updates",
                &format!(
                    "Keep in sync reads {title}'s library again each time openDJ starts after \
                     it changed. Import once reads it now, and again only when you ask."
                ),
            )
        });
        rows.push(theirs_row(
            &settings::import_theirs_key(id),
            title,
            settings::import_theirs_win(id),
        ));
        rows.push(PrefItem {
            choices: strings(&["Merge", title, "openDJ"]),
            chosen: match settings::import_cue_rule(id) {
                CueRule::Merge => 0,
                CueRule::Theirs => 1,
                CueRule::Mine => 2,
            },
            ..item(
                &settings::import_cues_key(id),
                SEGMENTED,
                "Cues",
                &format!(
                    "Merge keeps cues you set here. {title} replaces them. openDJ only takes \
                     {title}'s on tracks with no cues."
                ),
            )
        });
        let unless_edited = format!("{title} unless edited");
        rows.push(PrefItem {
            choices: strings(&[unless_edited.as_str(), "openDJ"]),
            chosen: i32::from(settings::import_grid_rule(id) == GridRule::Mine),
            ..item(
                &settings::import_grid_key(id),
                SEGMENTED,
                "Beat grids",
                &format!("openDJ only takes {title}'s grid on tracks with none."),
            )
        });
        if !on {
            rows.push(PrefItem {
                action: "Import".into(),
                ..item(
                    &format!("import_start:{id}"),
                    BUTTON,
                    &format!("Import from {title}"),
                    "",
                )
            });
            return rows;
        }
        if settings::import_once(id) {
            rows.push(PrefItem {
                action: "Import again".into(),
                ..item(
                    &format!("import_again:{id}"),
                    BUTTON,
                    "Import again",
                    &format!("Reads {title}'s library now."),
                )
            });
        }
        rows.push(PrefItem {
            action: "Stop".into(),
            ..item(&format!("import_stop:{id}"), BUTTON, "Stop importing", "")
        });
        let confirm = self.removing.as_deref() == Some(id);
        rows.push(PrefItem {
            action: if confirm { "Remove" } else { "Remove…" }.into(),
            ..item(
                &format!("import_remove:{id}"),
                BUTTON,
                "Remove import",
                &if confirm {
                    "Press again to remove. Tracks in your lists or music folder stay.".to_string()
                } else {
                    String::new()
                },
            )
        });
        rows
    }

    /// Turns `importer` on with the options on its page, and brings its
    /// library in.
    fn start_import(&mut self, importer: &dyn LibraryImport) {
        let (id, title) = (importer.id(), importer.title());
        self.open_import = Some(id.to_string());
        if settings::import_database(importer).is_none() {
            self.import_note = format!("Choose {title}'s library first.");
            return;
        }
        settings::set(&settings::import_remove_key(id), json!(false));
        // Turned on afresh, its lists come in again.
        settings::set(&settings::import_lists_mine_key(id), json!(false));
        settings::set(&settings::import_enabled_key(id), json!(true));
        (self.rescan)();
        self.library_note =
            format!("Bringing in {title}… tracks appear in your library when it is done.");
        self.import_note = self.library_note.clone();
    }

    /// A preset, Keep in sync or Import once, or who wins, picked on an
    /// app's import page. Returns false for ids that aren't those.
    pub(super) fn import_picked(&mut self, id: &str, index: usize) -> bool {
        if let Some(i) = id.strip_prefix("import_preset:").and_then(importer) {
            // Custom is what the ticks say; picking it changes nothing.
            let Some((_, Some(preset))) = PRESETS.get(index) else {
                self.refresh();
                return true;
            };
            for part in i.parts() {
                settings::set(
                    &settings::import_part_key(i.id(), part),
                    json!(preset.has(part)),
                );
            }
            for g in i.list_groups() {
                settings::set(
                    &settings::import_group_key(i.id(), g.id),
                    json!(preset.lists && g.on_by_default),
                );
            }
        } else if let Some(i) = id.strip_prefix("import_once:").and_then(importer) {
            settings::set(&settings::import_once_key(i.id()), json!(index == 1));
        } else if let Some(i) = id.strip_prefix("import_cues:").and_then(importer) {
            let rule = [CueRule::Merge, CueRule::Theirs, CueRule::Mine][index.min(2)];
            settings::set(&settings::import_cues_key(i.id()), json!(rule.id()));
        } else if let Some(i) = id.strip_prefix("import_grid:").and_then(importer) {
            let rule = [GridRule::TheirsUnlessEdited, GridRule::Mine][index.min(1)];
            settings::set(&settings::import_grid_key(i.id()), json!(rule.id()));
        } else {
            return false;
        }
        (self.rescan)();
        self.library_note = "Updating what comes in from other apps…".into();
        self.import_note = self.library_note.clone();
        self.refresh();
        true
    }

    /// An app's switch on Settings › Library › Import: on imports it with
    /// the options on its page, off stops it.
    pub(super) fn import_toggled(&mut self, id: &str, on: bool) -> bool {
        let Some(i) = id.strip_prefix("import_app:").and_then(importer) else {
            return false;
        };
        if on {
            self.start_import(i.as_ref());
        } else {
            settings::set(&settings::import_enabled_key(i.id()), json!(false));
        }
        self.refresh();
        true
    }

    /// A button or menu in the import wizard, or one of an import's own.
    /// Returns false for ids that aren't the importers'.
    pub(super) fn import_pressed(&mut self, id: &str) -> bool {
        if let Some(i) = id
            .strip_prefix("import_app:")
            .and_then(|i| i.strip_suffix("#fold"))
        {
            self.open_import = (self.open_import.as_deref() != Some(i)).then(|| i.to_string());
        } else if let Some(i) = id.strip_prefix("import_start:").and_then(importer) {
            self.start_import(i.as_ref());
        } else if let Some(i) = id.strip_prefix("import_again:").and_then(importer) {
            let key = settings::import_again_key(i.id());
            let again = settings::load()[key.as_str()].as_u64().unwrap_or(0);
            settings::set(&key, json!(again + 1));
            (self.rescan)();
            self.library_note = format!("Bringing in {} again…", i.title());
            self.import_note = self.library_note.clone();
        } else if let Some(i) = id.strip_prefix("import_stop:").and_then(importer) {
            settings::set(&settings::import_enabled_key(i.id()), json!(false));
        } else if let Some(i) = id.strip_prefix("import_remove:").and_then(importer) {
            if self.removing.as_deref() != Some(i.id()) {
                self.removing = Some(i.id().to_string());
            } else {
                self.removing = None;
                settings::set(&settings::import_enabled_key(i.id()), json!(false));
                settings::set(&settings::import_remove_key(i.id()), json!(true));
                (self.rescan)();
                self.library_note = format!("Removing what came in from {}…", i.title());
                self.import_note = self.library_note.clone();
            }
        } else if let Some(i) = id.strip_prefix("import_database:").and_then(importer) {
            choose(
                id,
                &format!("Choose {}'s database", i.title()),
                false,
                self.chosen_tx.clone(),
            );
            return true;
        } else if id == "import_wizard_db" {
            let title = self.wizard_importer().map(|i| i.title().to_string());
            choose(
                id,
                &format!("Choose {}'s database", title.unwrap_or_default()),
                false,
                self.chosen_tx.clone(),
            );
            return true;
        } else if let Some(i) = id.strip_prefix("import_lists:").and_then(importer) {
            let mut w = WizardState::new(i.as_ref());
            w.step = 1;
            w.only_lists = true;
            w.read_lists(i.as_ref());
            self.wizard = Some(w);
        } else if let Some(node) = id
            .strip_prefix("import_pick:")
            .and_then(|n| n.strip_suffix("#fold"))
            .and_then(|n| n.parse().ok())
        {
            if let Some(p) = self.wizard.as_mut().and_then(|w| w.picker.as_mut()) {
                p.toggle_open(node);
            }
        } else if id == "import_wizard_cancel" {
            self.wizard = None;
        } else if id == "import_wizard_back" {
            if let Some(w) = &mut self.wizard {
                w.step = w.step.saturating_sub(1);
            }
        } else if id == "import_wizard_next" {
            let Some(w) = &mut self.wizard else {
                return true;
            };
            if w.database.is_none() || !w.readable {
                return true;
            }
            if w.only_lists {
                if let Some(w) = self.wizard.take() {
                    if let Some(i) = importer(&w.importer) {
                        w.save_lists(i.as_ref());
                        (self.rescan)();
                        self.library_note = "Updating what comes in from other apps…".into();
                        self.import_note = self.library_note.clone();
                    }
                }
            } else if w.step < 2 {
                w.step += 1;
                if w.step == 1 {
                    if let Some(i) = importer(&w.importer) {
                        w.read_lists(i.as_ref());
                    }
                }
            } else if let Some(w) = self.wizard.take() {
                self.finish_wizard(w);
            }
        } else {
            return false;
        }
        self.refresh();
        true
    }

    /// Switches the page shown to its tab `tab`; the caller fills it.
    pub(super) fn show_tab(&self, tab: usize) {
        if let Some(app) = self.app.upgrade() {
            app.global::<Preferences>().set_tab(tab as i32);
        }
    }

    pub(super) fn wizard_importer(&self) -> Option<Box<dyn LibraryImport>> {
        self.wizard.as_ref().and_then(|w| importer(&w.importer))
    }

    /// Saves the wizard's choices and brings the library in.
    pub(super) fn finish_wizard(&mut self, w: WizardState) {
        let Some(i) = importer(&w.importer) else {
            return;
        };
        let id = i.id();
        // Only a database the DJ picked is saved, so the usual place is
        // followed if VirtualDJ moves it.
        let picked = w
            .database
            .clone()
            .filter(|d| Some(d) != i.database().as_ref());
        settings::set(
            &settings::import_database_key(id),
            json!(picked.map_or(String::new(), |d| d.to_string_lossy().into_owned())),
        );
        if w.picker.is_some() {
            w.save_lists(i.as_ref());
        } else {
            for g in i.list_groups() {
                settings::set(
                    &settings::import_group_key(id, g.id),
                    json!(w.groups.contains(&g.id)),
                );
            }
        }
        settings::set(&settings::import_theirs_key(id), json!(w.theirs_win));
        settings::set(&settings::import_remove_key(id), json!(false));
        // Turned on afresh, its lists come in again.
        settings::set(&settings::import_lists_mine_key(id), json!(false));
        settings::set(&settings::import_enabled_key(id), json!(true));
        // Its settings open up on the Import tab, shown now.
        self.show_tab(IMPORT_TAB);
        (self.rescan)();
        self.library_note = format!(
            "Bringing in {}… tracks appear in your library when it is done.",
            i.title()
        );
        self.import_note = self.library_note.clone();
    }
}

/// The presets on an app's import page, by name; Custom (None) is any
/// other set of ticks.
const PRESETS: [(&str, Option<Preset>); 4] = [
    (
        "Everything",
        Some(Preset {
            prep: true,
            library: true,
            lists: true,
        }),
    ),
    (
        "Tracks and lists",
        Some(Preset {
            prep: false,
            library: true,
            lists: true,
        }),
    ),
    (
        "Prep only",
        Some(Preset {
            prep: true,
            library: false,
            lists: false,
        }),
    ),
    ("Custom", None),
];

/// What a preset brings in: prep (cues, loops, grids and phrases), the
/// library side (new tracks, colors, ratings) and lists.
#[derive(Clone, Copy)]
struct Preset {
    prep: bool,
    library: bool,
    lists: bool,
}

impl Preset {
    fn has(self, part: ImportPart) -> bool {
        if part.is_prep() {
            self.prep
        } else {
            self.library
        }
    }
}

/// The preset `importer`'s ticks match, else Custom.
fn preset_of(importer: &dyn LibraryImport) -> usize {
    let parts = settings::import_parts(importer);
    let groups = settings::import_groups(importer);
    PRESETS
        .iter()
        .position(|(_, p)| {
            p.is_some_and(|p| {
                importer
                    .parts()
                    .into_iter()
                    .all(|part| p.has(part) == parts.contains(&part))
                    && importer
                        .list_groups()
                        .iter()
                        .all(|g| (p.lists && g.on_by_default) == groups.contains(&g.id))
            })
        })
        .unwrap_or(PRESETS.len() - 1)
}

/// What a part brings in, under its switch.
fn part_detail(part: ImportPart) -> &'static str {
    match part {
        ImportPart::NewTracks => "Off, only tracks you already have get the rest.",
        ImportPart::HotCues => "With their names and colors.",
        ImportPart::Grids => "Come in locked; grids you edited here stay.",
        ImportPart::Colors => "Track colors.",
        ImportPart::Ratings => "Stars, play counts and when last played.",
        ImportPart::MemoryCues | ImportPart::Loops | ImportPart::Phrases => "",
    }
}
