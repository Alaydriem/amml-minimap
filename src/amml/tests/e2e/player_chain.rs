use std::sync::{Arc, Mutex};

use alaydriem_minimap::services::{FaceLink, MapSession, PlayerReader, RosterQueue, WorldTracker};
use amm_ffi::host::{amm_host_key, amm_host_tick};
use amml_api::amml_abi::{ClientTick, JoinStarted, PlayerListUpdate, ProviderGone, ProviderReady};
use amml_api::testing::{FakeClient, FakeGame, FakePlayerEntry, FakePlayerList};
use amml_api::{
    ActorUniqueId, HookOrder, Listener, LocatorEntry, PlayerFaces, PlayerListAction, ProviderGoneExt, ProviderReadyExt,
    Rgba, Uuid, Vec3,
};
use minimap_core::config::MiniMapConfig;
use minimap_core::services::players::FaceBook;
use minimap_core::structs::draw::{DrawCommand, MapLayer};
use tempfile::TempDir;

use crate::{FakeFaces, FakeTerrain, Host, MinimapRig};

// the game side of the minimap on the manager of `Host`: the world tracker over its session, ticked by the fake
// loader's client tick, with a player in a loaded world, one other player on the locator bar, and the provider of
// faces of another mod
pub struct PlayerChain {
    // dropped before the tracker, and the tracker before the loader
    listeners: Vec<Listener>,
    tracker: Arc<Mutex<WorldTracker<MapSession>>>,
    host: Host,
}

impl PlayerChain {
    pub const OWN: i64 = 1;
    pub const OTHER: i64 = 2;
    // the own face and the other player's
    pub const BOTH: usize = 2;

    pub fn new() -> Self {
        let mut host = Host::new();
        let game = host.loader();
        game.offer::<ClientTick>();
        game.offer::<PlayerListUpdate>();
        game.offer::<JoinStarted>();
        for area in MinimapRig::AREAS.into_iter().chain(MinimapRig::PLAYER_AREAS) {
            game.offer_area(area);
        }
        game.set_window(Default::default());
        game.set_client(Self::client());
        FakeFaces::provide(game);
        let ctx = game.ctx_named("@alaydriem/minimap");
        let events = ctx.events();
        let roster = Arc::new(RosterQueue::new());
        let faces = Arc::new(FaceLink::new());
        let session = MapSession::new(host.session.take().unwrap());
        let tracker = WorldTracker::new(&ctx, session, &host.data_dir(), Arc::clone(&roster), Arc::clone(&faces));
        let tracker = Arc::new(Mutex::new(tracker));
        let ticking = Arc::clone(&tracker);
        let mut listeners = vec![
            events
                .listen::<ClientTick>(HookOrder::NORMAL, move |_, at| {
                    if let Some(client) = at.client() {
                        ticking.lock().unwrap().tick(&client);
                    }
                })
                .unwrap(),
        ];
        // as `MinimapListeners` hands the provider events to the face link
        let (ready, registry) = (Arc::clone(&faces), ctx.registry());
        listeners.push(
            events
                .listen::<ProviderReady>(HookOrder::NORMAL, move |event, _| {
                    if event.name() == Some(PlayerFaces::NAME) {
                        ready.refresh(&registry);
                    }
                })
                .unwrap(),
        );
        let gone = Arc::clone(&faces);
        listeners.push(
            events
                .listen::<ProviderGone>(HookOrder::NORMAL, move |event, _| {
                    if let Some(name) = event.name() {
                        gone.gone(name);
                    }
                })
                .unwrap(),
        );
        faces.refresh(&ctx.registry());
        listeners.extend(PlayerReader::listen(&events, &roster));
        let mut chain = Self { listeners, tracker, host };
        chain.run(3);
        chain
    }

    // the players shown by the press of the bind, and the heads of both drawn
    pub fn shown() -> Self {
        let mut chain = Self::new();
        chain.cycle_players();
        chain.run(10);
        chain
    }

    // the press of the players bind, with its default chord F3+H
    pub fn cycle_players(&mut self) {
        const H: u32 = 0x48;
        self.host.f3_chord(H);
    }

    // `count` game ticks, each followed by a manager frame
    pub fn run(&mut self, count: usize) {
        for _ in 0..count {
            self.host.now_ms += 50;
            amm_host_tick(self.host.now_ms);
            MinimapRig::tick(self.host.loader());
            self.host.frame();
        }
    }

    // the game's player list gets the other player under `name`
    pub fn join(&mut self, name: &str) {
        let entry = FakePlayerEntry {
            uuid: Uuid([5; 16]),
            actor_id: Self::OTHER,
            name: name.to_string(),
            xuid: "2".to_string(),
            skin: None,
        };
        let list = FakePlayerList { action: PlayerListAction::Add, entries: vec![entry] };
        self.host.loader().raise_player_list(&list);
    }

    // the world map bind, M, then frames until the map is laid out
    pub fn open_world_map(&mut self) {
        const M: u32 = 0x4D;
        self.host.now_ms += 1;
        amm_host_key(M, true, false, 0, self.host.now_ms);
        amm_host_key(M, false, false, 0, self.host.now_ms + 1);
        self.run(10);
    }

    // a left click at a point of the screen, then frames until the UI has answered it
    pub fn click(&mut self, (x, y): (f32, f32)) {
        self.host.pointer_move(x, y);
        self.run(2);
        self.host.pointer_button(x, y, true);
        self.run(2);
        self.host.pointer_button(x, y, false);
        self.run(5);
    }

    // the faces on the world map the manager painted last
    pub fn map_faces_drawn(&self) -> usize {
        self.count(MapLayer::Overlay, Self::is_face)
    }

    pub fn provider_gone(&mut self) {
        let name = amml_api::amml_abi::AmmlStr::from_str(PlayerFaces::NAME);
        let header = FakeGame::header::<ProviderGone>();
        self.host.loader().raise(&mut ProviderGone { header, name, major: 1 });
    }

    pub fn provider_ready(&mut self) {
        let name = amml_api::amml_abi::AmmlStr::from_str(PlayerFaces::NAME);
        let header = FakeGame::header::<ProviderReady>();
        self.host.loader().raise(&mut ProviderReady { header, name, major: 1, minor: 0 });
    }

    // the faces on the minimap the manager painted last
    pub fn faces_drawn(&self) -> usize {
        self.count(MapLayer::Hud, Self::is_face)
    }

    // the triangles of the arrow's fill colour: the arrow, or the pointer of the own head
    pub fn pointers_drawn(&self) -> usize {
        let [r, g, b, a] = MiniMapConfig::default().player_arrow_fill_color.to_be_bytes();
        let fill = minimap_core::structs::Rgba::new(r, g, b, a).packed();
        self.count(
            MapLayer::Hud,
            |command| matches!(command, DrawCommand::TriangleFilled { colour, .. } if *colour == fill),
        )
    }

    // the tracker leaves the world and its session ends, then the host; the folder comes back
    pub fn shutdown(self) -> TempDir {
        let Self { listeners, tracker, host } = self;
        drop(listeners);
        let Some(mut tracker) = Arc::into_inner(tracker).and_then(|tracker| tracker.into_inner().ok()) else {
            panic!("a listener still holds the tracker");
        };
        tracker.reset();
        tracker.into_sink().shutdown();
        host.shutdown()
    }

    pub fn config_file(&self) -> std::path::PathBuf {
        self.host.config_file()
    }

    fn is_face(command: &DrawCommand) -> bool {
        matches!(command, DrawCommand::Image { tex: FaceBook::TEXTURE, .. })
    }

    fn count(&self, layer: MapLayer, filter: impl Fn(&DrawCommand) -> bool) -> usize {
        let tracker = self.tracker.lock().unwrap();
        let runtime = tracker.sink().runtime();
        runtime.with_last_paint(layer, |paint| paint.draw.commands.iter().filter(|c| filter(c)).count())
    }

    fn client() -> FakeClient {
        let other = LocatorEntry {
            actor: ActorUniqueId(Self::OTHER),
            position: Vec3 { x: 20.0, y: 80.0, z: 8.5 },
            dimension: 0,
            color: Rgba { r: 0, g: 255, b: 0, a: 255 },
            live: true,
        };
        FakeClient {
            unique_id: Some(ActorUniqueId(Self::OWN)),
            locator_bar: vec![other],
            ..MinimapRig::player(0, FakeTerrain::world(&[(0, 0)]))
        }
    }
}

impl Default for PlayerChain {
    fn default() -> Self {
        Self::new()
    }
}
