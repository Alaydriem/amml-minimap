use std::sync::Arc;

use amml_api::amml_abi::{JoinStarted, PlayerListUpdate};
use amml_api::{
    Area, Ctx, Events, FaceRead, HookOrder, Listener, LocalPlayer, LocatorEntry, PlayerFaces, PlayerListAction,
    PlayerListUpdateExt,
};
use minimap_core::structs::player::{ChosenPlayer, FaceAnswer, PlayerKey, PlayerMark, PlayersSource, RosterChange};
use minimap_runtime::structs::ScanPlan;

use crate::services::{FaceLink, MinimapLog, RosterQueue};
use crate::traits::MapSink;

// reads what the game and the face provider know of the other players and hands it on. Every call but the listeners
// is for the game thread
pub struct PlayerReader {
    ctx: Ctx,
    roster: Arc<RosterQueue>,
    faces: Arc<FaceLink>,
    // buffers for one read, kept for their memory
    entries: Vec<LocatorEntry>,
    marks: Vec<PlayerMark>,
    pixels: Box<[u8; PlayerFaces::BYTES]>,
    // the local player's actor id in this world; a refused read keeps the last one
    own: Option<i64>,
    // the generation of the face link that the runtime holds revisions of
    generation: u64,
    log: MinimapLog,
}

impl PlayerReader {
    pub fn new(ctx: &Ctx, roster: Arc<RosterQueue>, faces: Arc<FaceLink>) -> Self {
        Self {
            ctx: *ctx,
            roster,
            faces,
            entries: Vec::with_capacity(LocalPlayer::LOCATOR_MAX),
            marks: Vec::with_capacity(LocalPlayer::LOCATOR_MAX),
            pixels: Box::new([0; PlayerFaces::BYTES]),
            own: None,
            generation: 0,
            log: MinimapLog::new(ctx.log()),
        }
    }

    // the player list and join listeners that fill `roster`. Both or none: empty when the loader refuses one
    pub fn listen(events: &Events, roster: &Arc<RosterQueue>) -> Vec<Listener> {
        let listed = Arc::clone(roster);
        let lists = events.listen::<PlayerListUpdate>(HookOrder::NORMAL, move |event, _| {
            Self::on_player_list(&listed, event);
        });
        let joining = Arc::clone(roster);
        let joins = events.listen::<JoinStarted>(HookOrder::NORMAL, move |_, _| joining.clear());
        match (lists, joins) {
            (Ok(lists), Ok(joins)) => {
                roster.set_listening(true);
                vec![lists, joins]
            }
            _ => Vec::new(),
        }
    }

    // the world was entered or left
    pub fn world_changed(&mut self) {
        self.own = None;
        self.log.players_reset();
    }

    // before the runtime ticks: the list changes and what can be read now, with or without a player
    pub fn before_tick<S: MapSink>(&mut self, player: Option<&LocalPlayer<'_>>, sink: &mut S) {
        self.roster.drain(|change| sink.roster(change));
        if self.roster.take_dropped() {
            self.log.player_list_full();
        }
        if let Some(own) = player.and_then(LocalPlayer::unique_id) {
            self.own = Some(own.0);
        }
        let generation = self.faces.generation();
        let reads = self.roster.listening()
            && self.ctx.supports(Area::ACTOR_LOCATOR_BAR)
            && self.ctx.supports(Area::ACTOR_UNIQUE_ID);
        let source = PlayersSource { reads, faces: self.faces.faces().is_some(), own_actor: self.own };
        if generation != self.generation {
            // the runtime forgets the revisions of the earlier provider
            sink.players_source(PlayersSource { faces: false, ..source });
            self.generation = generation;
        }
        let state = sink.players_source(source);
        self.log.players_ready(state);
    }

    // after the runtime ticked: what its plan asks for
    pub fn after_tick<S: MapSink>(&mut self, player: &LocalPlayer<'_>, plan: &ScanPlan, sink: &mut S) {
        if plan.read_players {
            self.read_marks(player, sink);
        }
        for request in &plan.face_requests {
            let answer = self.faces.read(self.generation, request.actor, request.revision, &mut self.pixels);
            let answer = match answer {
                Some(FaceRead::Copied(revision)) => {
                    FaceAnswer::Face { revision: revision.0.get(), pixels: &self.pixels[..] }
                }
                Some(FaceRead::Unchanged) => FaceAnswer::Unchanged,
                Some(FaceRead::NoFace) => FaceAnswer::NoFace,
                Some(FaceRead::Off) => FaceAnswer::Off,
                // the provider is gone, so no later request has one either
                None => break,
            };
            sink.face(request.actor, answer);
        }
    }

    fn read_marks<S: MapSink>(&mut self, player: &LocalPlayer<'_>, sink: &mut S) {
        if let Err(error) = player.locator_bar(&mut self.entries) {
            self.log.players_not_read(&error);
            return;
        }
        self.marks.clear();
        self.marks.extend(self.entries.iter().map(|entry| PlayerMark {
            actor: entry.actor.0,
            x: entry.position.x,
            z: entry.position.z,
            dim: entry.dimension,
            colour: [entry.color.r, entry.color.g, entry.color.b, entry.color.a],
            live: entry.live,
        }));
        sink.player_marks(&self.marks);
    }

    // on the thread of the game's packet handler: the texts are copied, cut and queued
    fn on_player_list(roster: &RosterQueue, event: &PlayerListUpdate) {
        let action = event.action();
        for entry in event.entries() {
            let uuid = entry.uuid().0;
            let change = match action {
                PlayerListAction::Add => {
                    let Some(actor) = entry.actor_id() else { continue };
                    RosterChange::Add {
                        uuid,
                        actor: actor.0,
                        name: ChosenPlayer::clean_name(entry.name().unwrap_or("")),
                        xuid: entry.xuid().unwrap_or("").chars().take(PlayerKey::MAX_XUID_CHARS).collect(),
                    }
                }
                PlayerListAction::Remove => RosterChange::Remove { uuid },
            };
            roster.push(change);
        }
    }
}
