//! The workspace: schema sidebar, query tabs, and the status bar.
//!
//! This module owns the workspace's state and its window commands;
//! [`tabs`] opens, closes and switches tabs, [`challenges`] gives
//! challenge tabs their sandboxes, [`drafts`] saves them, [`progress`] saves
//! progress, [`runs`] submits runs and reads the schema, and [`layout`]
//! draws it.

mod challenges;
mod copy;
mod drafts;
mod hints;
mod layout;
mod palette;
mod progress;
mod reveal;
mod runs;
mod tab_strip;
mod tabs;

use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, Subscription, Task, WeakEntity,
    Window, component::input::EditorState,
};
use quarry_engine::session::Session;
use quarry_store::drafts::{Draft, DraftStore, Drafts};
use quarry_ui_kit::{Aurora, Pulse};

use self::challenges::Challenges;
pub use self::{
    challenges::NOT_A_CHALLENGE,
    copy::NOTE_TIME,
    drafts::{AUTOSAVE, SavedTabs, save_in_order},
    hints::HINTS_NEED_A_CHALLENGE,
    progress::{Save, SaveQueue, SavedProgress},
    reveal::{NOTHING_TO_START_OVER, REVEAL_CANCEL, REVEAL_CONFIRM},
    tab_strip::tab_element_id,
};
use super::{
    editor,
    inspector::InspectorRegistry,
    palette::{PaletteSourceRegistry, dialog::Palette},
    query_tab::QueryTab,
    schema::SchemaTree,
};
use crate::{
    model::{
        save_order::SaveOrder,
        statements::RunOutput,
        tabs::{Tab, TabId, TabList},
    },
    shell::actions::{self, CycleTheme, FocusEditor, FocusSidebar, ToggleInspector, ToggleSidebar},
    tracks::Tracks,
};

/// How often the workspace polls the session: about 30 times a second.
pub const POLL: Duration = Duration::from_millis(33);

/// Width of the open sidebar.
pub const SIDEBAR_WIDTH: f32 = 240.0;

/// Width of the open inspector.
pub const INSPECTOR_WIDTH: f32 = 280.0;

/// What a workspace runs on: a session for plain tabs, named in the
/// status bar, and the challenge tracks.
pub struct Databases {
    /// The session plain tabs share.
    pub session: Session,
    /// What the status bar calls it.
    pub name: String,
    /// The challenge tracks.
    pub tracks: Tracks,
}

/// What a workspace was saved with: its tabs and the progress made.
pub struct Saved {
    /// The tabs and their drafts.
    pub tabs: SavedTabs,
    /// Progress through the challenges.
    pub progress: SavedProgress,
}

/// The main window's content.
///
/// Every tab in `tabs` has a view in `views`; challenge tabs also have a
/// sandbox in `challenges`.
pub struct Workspace {
    session: Session,
    database: String,
    tabs: TabList,
    views: BTreeMap<TabId, Entity<QueryTab>>,
    challenges: Challenges,
    closed: Vec<Draft>,
    store: Arc<dyn DraftStore>,
    open_problem: Option<String>,
    save_problem: Option<String>,
    autosave: Option<Task<()>>,
    saves: Arc<Mutex<SaveOrder>>,
    schema: Entity<SchemaTree>,
    sidebar_open: bool,
    inspector_open: bool,
    inspector: Rc<InspectorRegistry>,
    pulse: Option<Pulse>,
    focus: FocusHandle,
    sidebar_focus: FocusHandle,
    schema_read: Option<Task<()>>,
    note: Option<String>,
    note_timer: Option<Task<()>>,
    copying: Option<Task<()>>,
    palette: Rc<PaletteSourceRegistry>,
    shown_palette: WeakEntity<Palette>,
    _quit: Subscription,
}

impl Workspace {
    /// A workspace on `databases`, with the tabs and progress in `saved`.
    pub fn new(
        databases: Databases,
        saved: Saved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (store, drafts, problem) = saved.tabs.open();
        let challenges = Challenges::new(databases.tracks, saved.progress);
        let mut workspace = Self {
            session: databases.session,
            database: databases.name,
            tabs: restored_tabs(&drafts, &challenges),
            views: BTreeMap::new(),
            challenges,
            closed: drafts.closed.clone(),
            store,
            open_problem: problem,
            save_problem: None,
            autosave: None,
            saves: Arc::default(),
            schema: cx.new(|_| SchemaTree::default()),
            sidebar_open: true,
            inspector_open: !drafts.inspector_hidden,
            inspector: Rc::new(InspectorRegistry::standard()),
            pulse: None,
            focus: cx.focus_handle(),
            sidebar_focus: cx.focus_handle().tab_index(0).tab_stop(false),
            schema_read: None,
            note: None,
            note_timer: None,
            copying: None,
            palette: Rc::new(PaletteSourceRegistry::standard()),
            shown_palette: WeakEntity::new_invalid(),
            _quit: Self::save_on_quit(cx),
        };
        workspace.start(&drafts, window, cx);
        workspace
    }

    /// Opens the saved tabs, reads the schema, checks the hint policy's menu
    /// item, and saves when the window closes.
    fn start(&mut self, drafts: &Drafts, window: &mut Window, cx: &mut Context<Self>) {
        self.add_views(drafts, window, cx);
        self.read_schema(cx);
        cx.set_menus(actions::menus(self.challenges.policy));
        Self::save_on_close(window.window_handle().window_id(), cx);
    }

    /// Saves the tabs when the app quits, for as long as the subscription
    /// lives.
    fn save_on_quit(cx: &mut Context<Self>) -> Subscription {
        cx.on_app_quit(|workspace, cx| {
            workspace.save_before_quit(cx);
            async {}
        })
    }

    /// Creates a view per tab, with its saved text, and a sandbox per saved
    /// challenge tab; a fresh start shows the welcome query.
    fn add_views(&mut self, drafts: &Drafts, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<TabId> = self.tabs.tabs().iter().map(|tab| tab.id).collect();
        for id in ids {
            let saved = drafts.tabs.iter().find(|draft| draft.id == id);
            let text = saved.map_or(editor::WELCOME, |draft| draft.text.as_str());
            self.add_view(id, text, window, cx);
            if let Some(draft) = saved {
                self.restore_sandbox(draft, cx);
            }
        }
    }

    /// The open tabs and which is active.
    pub fn tabs(&self) -> &TabList {
        &self.tabs
    }

    /// The active tab's editor.
    pub fn editor(&self, cx: &App) -> Entity<EditorState> {
        self.active_tab().read(cx).editor().clone()
    }

    /// The active tab's latest run.
    pub fn run_output<'a>(&self, cx: &'a App) -> &'a RunOutput {
        self.active_tab().read(cx).output(cx)
    }

    /// The sidebar's schema tree.
    pub fn schema(&self) -> &Entity<SchemaTree> {
        &self.schema
    }

    /// Whether the sidebar is shown.
    pub fn sidebar_open(&self) -> bool {
        self.sidebar_open
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    /// Whether the inspector is shown.
    pub fn inspector_open(&self) -> bool {
        self.inspector_open
    }

    /// Shows or hides the inspector, and saves the choice.
    fn toggle_inspector(&mut self, _: &ToggleInspector, _: &mut Window, cx: &mut Context<Self>) {
        self.inspector_open = !self.inspector_open;
        self.schedule_save(cx);
        cx.notify();
    }

    /// Focuses the sidebar's first table. A closed sidebar opens first, and
    /// focus moves once it has been drawn and its rows are tab stops.
    fn focus_sidebar(&mut self, _: &FocusSidebar, window: &mut Window, cx: &mut Context<Self>) {
        let container = self.sidebar_focus.clone();
        if self.sidebar_open {
            focus_first_stop(&container, window, cx);
            return;
        }
        self.sidebar_open = true;
        window.on_next_frame(move |window, cx| focus_first_stop(&container, window, cx));
        cx.notify();
    }

    /// Opens the sidebar if it is closed, then expands table `name`,
    /// scrolls to it and focuses its row. A table that is gone re-reads the
    /// schema and focuses nothing.
    pub fn reveal_table(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let revealed = self
            .schema
            .update(cx, |tree, cx| tree.reveal(name, window, cx));
        if !revealed {
            self.read_schema(cx);
            return;
        }
        self.sidebar_open = true;
        cx.notify();
    }

    fn focus_editor(&mut self, _: &FocusEditor, window: &mut Window, cx: &mut Context<Self>) {
        self.editor(cx)
            .update(cx, |state, cx| state.focus(window, cx));
    }

    fn cycle_theme(_: &mut Self, _: &CycleTheme, _: &mut Window, cx: &mut Context<Self>) {
        let next = Aurora::preference(cx).next();
        Aurora::set_preference(next, cx);
    }
}

/// Focuses the first keyboard stop inside `container`.
fn focus_first_stop(container: &FocusHandle, window: &mut Window, cx: &mut App) {
    window.focus(container, cx);
    window.focus_next(cx);
}

/// The saved tabs as a [`TabList`]; none saved opens "Query 1". A challenge
/// tab that still exists takes its title from the catalog, so a renamed
/// challenge shows its new title; any other tab keeps its saved title.
fn restored_tabs(drafts: &Drafts, challenges: &Challenges) -> TabList {
    let tabs = drafts
        .tabs
        .iter()
        .map(|draft| Tab {
            id: draft.id,
            title: challenges
                .title_of(draft)
                .unwrap_or_else(|| draft.title.clone()),
        })
        .collect();
    TabList::restore(tabs, drafts.active)
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
