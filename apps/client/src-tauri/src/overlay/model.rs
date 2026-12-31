//! What `overlay.json` holds.
use serde::{Deserialize, Serialize};

/// Where toasts go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// XSOverlay if it runs, otherwise OVR Toolkit.
    #[default]
    Auto,
    Xsoverlay,
    Ovrtoolkit,
    Off
}

/// Which events send a toast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotifySettings {
    pub to: Target,
    /// Shocks and OWO.
    pub shocks: bool,
    pub toys: bool,
    /// Every other control.
    pub controls: bool,
    /// Someone joined.
    pub viewers: bool,
    /// Stop everything and resume.
    pub stop: bool,
    pub automations: bool,
    pub requests: bool,
    pub headset_charge: Option<u8>
}

impl NotifySettings {
    pub fn charge_point(&self) -> Option<u8> {
        self.headset_charge.filter(|_| self.to != Target::Off)
    }
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self { to: Target::Auto, shocks: true, toys: false, controls: false, viewers: true, stop: true, automations: false, requests: true, headset_charge: None }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    #[default]
    Left,
    Right
}

pub const PANEL_WIDTH_CM: std::ops::RangeInclusive<f32> = 15.0..=45.0;
pub const PANEL_OPACITY: std::ops::RangeInclusive<f32> = 0.3..=1.0;

/// The panel on your wrist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelSettings {
    pub enabled: bool,
    pub hand: Hand,
    /// Within `PANEL_WIDTH_CM`.
    pub dock_width_cm: f32,
    /// 0.3–1.
    pub opacity: f32,
    /// Fully shown within this angle between the panel's face and your eyes; it fades out over the
    /// next 15°.
    pub show_within_deg: f32,
    pub vr_batteries: bool,
    pub movable: bool,
    pub floating_at: Option<[[f32; 4]; 3]>,
    pub wrist_at: Option<[[f32; 4]; 3]>
}

impl Default for PanelSettings {
    fn default() -> Self {
        Self { enabled: true, hand: Hand::Left, dock_width_cm: 24.0, opacity: 0.9, show_within_deg: 35.0, vr_batteries: false, movable: false, floating_at: None, wrist_at: None }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Spot {
    TopLeft,
    TopCenter,
    TopRight,
    #[default]
    BottomLeft,
    BottomCenter,
    BottomRight
}

impl Spot {
    pub const ALL: [Self; 6] = [Self::TopLeft, Self::TopCenter, Self::TopRight, Self::BottomLeft, Self::BottomCenter, Self::BottomRight];

    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopCenter => "Top center",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomCenter => "Bottom center",
            Self::BottomRight => "Bottom right"
        }
    }

    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    pub fn side(self) -> f32 {
        match self {
            Self::TopLeft | Self::BottomLeft => -1.0,
            Self::TopCenter | Self::BottomCenter => 0.0,
            Self::TopRight | Self::BottomRight => 1.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HudCard {
    Status,
    Location,
    LastAction,
    RadialHelper,
    Remotes,
    ControlledBy,
    Leash,
    Toys,
    Warnings,
    VoiceCommands
}

impl HudCard {
    pub const ALL: [Self; 10] = [
        Self::Status,
        Self::Location,
        Self::LastAction,
        Self::RadialHelper,
        Self::Remotes,
        Self::ControlledBy,
        Self::Leash,
        Self::Toys,
        Self::Warnings,
        Self::VoiceCommands
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSpot {
    pub card: HudCard,
    pub spot: Spot
}

/// How the HUD keeps up with your head.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Follow {
    /// Stays put in the world while you look around a little, then glides back to its place.
    #[default]
    Lazy,
    /// Moves exactly with your view.
    Glued
}

/// The HUD at the edges of your view. Display only: nothing on it is pressed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HudSettings {
    pub enabled: bool,
    pub cards: Vec<CardSpot>,
    /// How far in from the edges of your view, in degrees, 0–25.
    pub inset_deg: f32,
    /// 0.5–2, 1 is the usual size. It keeps that size in your view at any distance.
    pub size: f32,
    /// 0.3–1.
    pub opacity: f32,
    /// In meters, 0.5–3.
    pub distance: f32,
    pub follow: Follow,
    /// How fast Lazy glides back, 0.1–1.
    pub catch_up: f32,
    /// Hidden while the wrist panel shows: it shows the same things.
    pub hide_with_panel: bool,
    pub gaze: bool,
    pub away_opacity: f32,
    pub gaze_fix: Option<[f32; 2]>,
    /// What's on it.
    pub status: bool,
    pub viewers: bool,
    pub last_action: bool,
    pub toys: bool,
    pub leash: bool,
    pub warnings: bool,
    pub location: bool,
    pub radial_helper: bool,
    pub remotes: bool,
    pub controlled_by: bool,
    pub voice_commands: bool
}

impl Default for HudSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            cards: HudCard::ALL.map(|card| CardSpot { card, spot: Spot::default() }).to_vec(),
            inset_deg: 0.0,
            size: 1.0,
            opacity: 0.85,
            distance: 1.5,
            follow: Follow::Lazy,
            catch_up: 0.5,
            hide_with_panel: true,
            gaze: false,
            away_opacity: 0.25,
            gaze_fix: None,
            status: true,
            viewers: true,
            last_action: true,
            toys: false,
            leash: false,
            warnings: true,
            location: false,
            radial_helper: true,
            remotes: false,
            controlled_by: true,
            voice_commands: true
        }
    }
}

impl HudSettings {
    pub fn on(&mut self, card: HudCard) -> &mut bool {
        match card {
            HudCard::Status => &mut self.status,
            HudCard::Location => &mut self.location,
            HudCard::LastAction => &mut self.last_action,
            HudCard::RadialHelper => &mut self.radial_helper,
            HudCard::Remotes => &mut self.remotes,
            HudCard::ControlledBy => &mut self.controlled_by,
            HudCard::Leash => &mut self.leash,
            HudCard::Toys => &mut self.toys,
            HudCard::Warnings => &mut self.warnings,
            HudCard::VoiceCommands => &mut self.voice_commands
        }
    }

    pub fn is_on(&self, card: HudCard) -> bool {
        match card {
            HudCard::Status => self.status,
            HudCard::Location => self.location,
            HudCard::LastAction => self.last_action,
            HudCard::RadialHelper => self.radial_helper,
            HudCard::Remotes => self.remotes,
            HudCard::ControlledBy => self.controlled_by,
            HudCard::Leash => self.leash,
            HudCard::Toys => self.toys,
            HudCard::Warnings => self.warnings,
            HudCard::VoiceCommands => self.voice_commands
        }
    }

    pub fn spot_of(&self, card: HudCard) -> Spot {
        self.cards.iter().find(|at| at.card == card).map_or_else(Spot::default, |at| at.spot)
    }

    pub fn cards_at(&self, spot: Spot) -> Vec<HudCard> {
        self.cards.iter().filter(|at| at.spot == spot && self.is_on(at.card)).map(|at| at.card).collect()
    }

    pub fn uses(&self, spot: Spot) -> bool {
        self.enabled && self.cards.iter().any(|at| at.spot == spot && self.is_on(at.card))
    }

    pub fn put(&mut self, card: HudCard, spot: Spot) {
        self.cards.retain(|at| at.card != card);
        self.cards.push(CardSpot { card, spot });
    }

    pub fn swap(&mut self, a: HudCard, b: HudCard) {
        let find = |card| self.cards.iter().position(|at| at.card == card);
        if let (Some(a), Some(b)) = (find(a), find(b)) {
            self.cards.swap(a, b);
        }
    }

    pub fn complete(&mut self) {
        let mut seen = Vec::new();
        self.cards.retain(|at| {
            let new = !seen.contains(&at.card);
            seen.push(at.card);
            new
        });
        self.cards.extend(HudCard::ALL.into_iter().filter(|card| !seen.contains(card)).map(|card| CardSpot { card, spot: Spot::default() }));
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    pub notify: NotifySettings,
    pub panel: PanelSettings,
    pub hud: HudSettings,
    /// Avatar id -> the controls on its Pinned page, in order (see `super::panel::pinned`).
    pub pinned: std::collections::BTreeMap<String, Vec<String>>
}
