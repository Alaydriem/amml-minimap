use minimap_core::services::players::{ChosenPlayers, FaceBook, PlayerRoster};
use minimap_core::services::ui::{MapUi, PlayerList, WaypointFilter};
use minimap_core::services::waypoints::WaypointStore;
use minimap_core::structs::draw::{DrawList, MapLayer, TextureOp};
use minimap_core::structs::player::{FaceAnswer, PlayerKey, PlayersState, RosterChange};
use minimap_core::structs::ui::{HintKeys, HoverInfo, MapAction, UiFrame};
use minimap_core::structs::view::ViewState;
use minimap_core::structs::waypoint::{Waypoint, WaypointSource};
use minimap_ui::map::LayerTextures;
use minimap_ui::runtime::LayerPainter;
use minimap_ui::testing::{HarnessEvent, PassOutput, UiHarness};

use crate::support::Frames;

// a world map with the panels: seven named waypoints in the Overworld, the player at (214, 70, -88)
pub struct Scene {
    pub harness: UiHarness,
    pub painter: LayerPainter,
    pub textures: LayerTextures,
    pub ui: MapUi,
    pub view: ViewState,
    pub waypoints: Vec<Waypoint>,
    pub rows: Vec<usize>,
    pub dim: i32,
    // what is under the cursor; none by default
    pub hover: Option<HoverInfo<'static>>,
    pub mesh: PassOutput,
    pub actions: Vec<MapAction>,
    // who is online, who is chosen, their faces and the list made of them; the player is actor OWN
    pub roster: PlayerRoster,
    pub chosen: ChosenPlayers,
    pub faces: FaceBook,
    pub players: PlayerList,
    pub players_state: PlayersState,
}

impl Scene {
    pub const PLAYER: (i32, i32, i32) = (214, 70, -88);
    pub const OWN: i64 = 1;
    pub const NAMES: [(&'static str, i32, i32); 7] = [
        ("Base", 214, -88),
        ("Iron farm", 342, -31),
        ("Village", 64, 40),
        ("Nether portal", 290, -170),
        ("Slime farm", 120, -150),
        ("Shipwreck", 10, -120),
        ("Death point", 305, 70),
    ];

    pub fn new(list_open: bool) -> Self {
        let mut store = WaypointStore::new(16, 1);
        for (name, x, z) in Self::NAMES {
            let _ = store.add(name, 0, (x, 70, z), WaypointSource::Manual, 0);
        }
        let mut ui = MapUi::new(1.0);
        let mut view = ViewState::new(5);
        view.zoom = 2.5;
        if list_open {
            ui.apply(MapAction::ToggleList, "", 0, &mut view, &mut store, 0);
        }
        let waypoints = store.waypoints().to_vec();
        let rows = (0..waypoints.len()).collect();
        Self {
            harness: UiHarness::new(),
            painter: LayerPainter::new(),
            textures: LayerTextures::new(1),
            ui,
            view,
            waypoints,
            rows,
            dim: 0,
            hover: None,
            mesh: PassOutput::new(),
            actions: Vec::new(),
            roster: PlayerRoster::new(),
            chosen: ChosenPlayers::new(),
            faces: FaceBook::new(),
            players: PlayerList::new(),
            players_state: PlayersState::Ready,
        }
    }

    // a player who is online, known by `x<actor>`
    pub fn join(&mut self, actor: i64, name: &str) {
        let mut uuid = [0; 16];
        uuid[..8].copy_from_slice(&actor.to_le_bytes());
        let change = RosterChange::Add { uuid, actor, name: name.to_owned(), xuid: format!("x{actor}") };
        self.roster.apply(change, &mut self.chosen);
    }

    pub fn leave(&mut self, actor: i64) {
        let mut uuid = [0; 16];
        uuid[..8].copy_from_slice(&actor.to_le_bytes());
        self.roster.apply(RosterChange::Remove { uuid }, &mut self.chosen);
    }

    pub fn choose(&mut self, actor: i64, name: &str) {
        let _ = self.chosen.toggle(&PlayerKey::Xuid(format!("x{actor}")), name);
    }

    pub fn face(&mut self, actor: i64) {
        self.faces.requests(&[actor], &mut Vec::new());
        self.faces.answer(actor, FaceAnswer::Face { revision: 1, pixels: &[200; 4096] });
    }

    pub fn open_players(&mut self) {
        let mut store = WaypointStore::new(1, 1);
        self.ui.apply(MapAction::TogglePlayerList, "", 0, &mut self.view, &mut store, 0);
    }

    // one frame with the cursor at `cursor`; the actions it returned are kept
    pub fn frame(&mut self, cursor: (f32, f32), left_down: bool, events: &[HarnessEvent]) {
        let mut filter = WaypointFilter::new();
        filter.set_query(self.painter.search());
        filter.collect(&self.waypoints, self.dim, &mut self.rows);
        self.players.rebuild(&self.roster, &self.chosen, Some(Self::OWN), self.painter.player_search());
        self.players.refresh_faces(&self.faces);
        let atlas = self.players.has_faces().then(|| vec![self.faces.atlas().to_vec()]);
        let (width, height) = FaceBook::ATLAS;
        let upload = [TextureOp::Upload { tex: FaceBook::TEXTURE, width, height, buffer: 0 }];
        let frame = UiFrame {
            players: &self.players,
            players_state: self.players_state,
            panels: true,
            ui: &self.ui,
            view: &self.view,
            waypoints: &self.waypoints,
            rows: &self.rows,
            in_dimension: WaypointFilter::count_in(&self.waypoints, self.dim),
            player_block: Self::PLAYER,
            dim: self.dim,
            hover: self.hover,
            keys: HintKeys { toggle: "M" },
        };
        let input = Frames::input(cursor, left_down, events);
        let (painter, textures, actions) = (&mut self.painter, &mut self.textures, &mut self.actions);
        actions.clear();
        self.harness.run(&input, &mut self.mesh, |ctx| {
            textures.ensure_context(ctx);
            if let Some(buffers) = &atlas {
                textures.apply(ctx, &upload, buffers);
            }
            actions.extend_from_slice(painter.paint(ctx, MapLayer::Overlay, &DrawList::new(), textures, Some(&frame)));
        });
    }

    // two frames, so new panels are laid out and visible
    pub fn settle(&mut self) {
        self.frame((1200.0, 700.0), false, &[]);
        self.frame((1200.0, 700.0), false, &[]);
    }

    pub fn centre_of(&self, text: &str) -> (f32, f32) {
        let found = self.mesh.text_rects.iter().rev().find(|t| self.mesh.text_of(t) == text);
        let rect = found.map(|t| t.rect).unwrap_or_else(|| panic!("{text} not drawn"));
        ((rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5)
    }

    pub fn right_of(&self, text: &str) -> f32 {
        let found = self.mesh.text_rects.iter().rev().find(|t| self.mesh.text_of(t) == text);
        found.map(|t| t.rect[2]).unwrap_or_else(|| panic!("{text} not drawn"))
    }

    // moves onto `text`, presses and releases; returns the actions of the release frame
    pub fn click(&mut self, text: &str) -> Vec<MapAction> {
        let at = self.centre_of(text);
        self.frame(at, false, &[]);
        self.frame(at, true, &[]);
        self.frame(at, false, &[]);
        self.actions.clone()
    }
}
