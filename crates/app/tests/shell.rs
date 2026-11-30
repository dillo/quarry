//! Start-up: the main window opens on the sample database, the menus come
//! from the command table, and commands have key bindings.

use std::{cell::Cell, path::Path, rc::Rc};

use gpui_kit::{Menu, MenuItem, TestAppContext, px};
use quarry::shell::{actions, store, window};
use quarry_challenges::hints::HintPolicyRegistry;
use quarry_store::drafts::Drafts;
use quarry_ui_kit::{Aurora, Preference};

#[gpui_kit::test]
fn the_main_window_opens_on_the_sample(cx: &mut TestAppContext) {
    let opened = cx.update(|cx| {
        gpui_kit::init(cx);
        actions::install(cx);
        assert_eq!(Aurora::install(Preference::Dark, cx), Ok(()));
        window::open_main(store::saved(None), cx)
    });
    assert_eq!(opened, Ok(()));
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn the_window_has_a_transparent_titlebar_and_the_default_size(cx: &mut TestAppContext) {
    let options = cx.update(|cx| window::options(cx));
    let titlebar = options.titlebar.unwrap_or_default();
    assert!(titlebar.appears_transparent);
    assert_eq!(titlebar.title.as_deref(), Some("Quarry"));
    let (width, height) = window::WINDOW_SIZE;
    let bounds = options.window_bounds.map(|b| b.get_bounds().size);
    assert_eq!(
        bounds.map(|s| (s.width, s.height)),
        Some((px(width), px(height)))
    );
}

#[test]
fn every_command_but_the_copy_formats_and_hints_has_a_key_binding() {
    let bound: Vec<&str> = actions::key_bindings()
        .iter()
        .map(|binding| binding.action().name())
        .collect();
    let unbound = [
        "quarry::CopyCsv",
        "quarry::CopyJson",
        "quarry::ShowNextHint",
        "quarry::RevealSolution",
        "quarry::StartOverClean",
        "quarry::HintsProgressive",
        "quarry::HintsAlways",
        "quarry::HintsOff",
    ];
    let commands = actions::commands();
    assert_eq!(commands.len(), 27);
    for command in commands {
        let name = (command.action)().name();
        assert!(
            bound.contains(&name) != unbound.contains(&name),
            "{name} has no key binding"
        );
    }
}

/// Every command's label and its action's name, in menu order.
const ACTIONS: [(&str, &str); 27] = [
    ("Quit Quarry", "Quit"),
    ("New Tab", "NewTab"),
    ("Close Tab", "CloseTab"),
    ("Copy as TSV", "CopyTsv"),
    ("Copy as CSV", "CopyCsv"),
    ("Copy as JSON", "CopyJson"),
    ("Run Statement", "RunStatement"),
    ("Run All", "RunAll"),
    ("Check Answer", "CheckAnswer"),
    ("Explain", "Explain"),
    ("Cancel", "CancelRun"),
    ("Previous Challenge", "PreviousChallenge"),
    ("Next Challenge", "NextChallenge"),
    ("Show Next Hint", "ShowNextHint"),
    ("Reveal Solution…", "RevealSolution"),
    ("Start Over Clean", "StartOverClean"),
    ("Hints: Progressive", "HintsProgressive"),
    ("Hints: Always Available", "HintsAlways"),
    ("Hints: Off", "HintsOff"),
    ("Open Palette", "OpenPalette"),
    ("Next Tab", "NextTab"),
    ("Previous Tab", "PreviousTab"),
    ("Toggle Sidebar", "ToggleSidebar"),
    ("Toggle Inspector", "ToggleInspector"),
    ("Focus Sidebar", "FocusSidebar"),
    ("Focus Editor", "FocusEditor"),
    ("Cycle Theme", "CycleTheme"),
];

#[test]
fn every_command_makes_its_own_action() {
    let made: Vec<(&str, &str)> = actions::commands()
        .iter()
        .map(|command| {
            let name = (command.action)().name();
            (command.label, name.trim_start_matches("quarry::"))
        })
        .collect();
    assert_eq!(made, ACTIONS);
}

/// Every item's name in `menus`, a submenu's after its menu's, and whether
/// it is checked.
fn menu_items(menus: &[Menu]) -> Vec<(String, bool)> {
    menus
        .iter()
        .flat_map(|menu| &menu.items)
        .flat_map(|item| match item {
            MenuItem::Action { name, checked, .. } => vec![(name.to_string(), *checked)],
            MenuItem::Submenu(menu) => menu_items(std::slice::from_ref(menu)),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn the_menus_are_the_command_table_in_order() {
    let menus = actions::menus("progressive");
    let names: Vec<&str> = menus.iter().map(|menu| menu.name.as_ref()).collect();
    assert_eq!(names, ["Quarry", "File", "Edit", "Query", "View"]);
    let items: Vec<String> = menu_items(&menus)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let labels: Vec<&str> = actions::commands()
        .iter()
        .map(|command| command.label.trim_start_matches("Hints: "))
        .collect();
    assert_eq!(items, labels);
    assert_eq!(items[3..6], ["Copy as TSV", "Copy as CSV", "Copy as JSON"]);
    assert_eq!(items[6..8], ["Run Statement", "Run All"]);
}

#[test]
fn the_current_hint_policy_is_checked_in_the_hints_submenu() {
    let submenus = |policy| {
        let menus = actions::menus(policy);
        let items = menus.into_iter().flat_map(|menu| menu.items);
        items
            .filter_map(|item| match item {
                MenuItem::Submenu(menu) => Some((menu.name.to_string(), menu_items(&[menu]))),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let off = submenus("off");
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].0, "Hints");
    let checked: Vec<bool> = off[0].1.iter().map(|(_, checked)| *checked).collect();
    assert_eq!(checked, [false, false, true]);
    assert!(submenus("progressive")[0].1[0].1);
}

#[test]
fn every_hint_policy_has_a_command() {
    let policies = HintPolicyRegistry::standard();
    let known: Vec<(String, &str)> = policies
        .policies()
        .map(|policy| (format!("Hints: {}", policy.label()), policy.id()))
        .collect();
    let commands: Vec<(String, &str)> = actions::commands()
        .iter()
        .filter_map(|command| Some((command.label.to_owned(), command.hint_policy?)))
        .collect();
    assert_eq!(commands, known);
}

#[test]
fn the_store_lives_in_application_support() {
    let path = store::default_path();
    let path = path.as_deref().map(Path::to_string_lossy);
    assert!(
        path.as_deref()
            .is_some_and(|p| p.ends_with("Library/Application Support/Quarry/quarry.db")),
        "{path:?}"
    );
}

#[test]
fn a_store_that_cannot_open_keeps_nothing_and_says_why() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "not a folder").expect("a file");
    let saved = store::saved(Some(&blocker.join("quarry.db")));
    assert!(
        saved
            .tabs
            .problem
            .is_some_and(|p| p.starts_with("Cannot open"))
    );
    assert_eq!(saved.tabs.store.load(), Ok(Drafts::default()));
    assert_eq!(saved.tabs.store.save(&Drafts::default()), Ok(()));
    let none = store::saved(None);
    assert_eq!(
        none.tabs.problem.as_deref(),
        Some("There is no home folder to save drafts in.")
    );
}

#[test]
fn a_store_that_opens_has_no_problem() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let saved = store::saved(Some(&dir.path().join("quarry.db")));
    assert_eq!(saved.tabs.problem, None);
}

#[gpui_kit::test]
fn closing_the_last_window_is_noticed(cx: &mut TestAppContext) {
    let closed = Rc::new(Cell::new(false));
    let seen = Rc::clone(&closed);
    cx.update(|cx| {
        gpui_kit::init(cx);
        actions::install(cx);
        assert_eq!(Aurora::install(Preference::Dark, cx), Ok(()));
        window::on_last_window_closed(cx, move |_| seen.set(true));
        assert_eq!(window::open_main(store::saved(None), cx), Ok(()));
    });
    let windows = cx.windows();
    assert!(!closed.get());
    for window in windows {
        assert!(
            window
                .update(cx, |_, window, _| window.remove_window())
                .is_ok()
        );
    }
    cx.run_until_parked();
    assert!(closed.get());
}
