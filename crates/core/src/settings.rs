//! Versioned application settings and framework-independent dock layout model.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::CoreError;
use crate::media::PlaybackResolution;
use crate::shortcut::validate_shortcut_overrides;

/// Current settings JSON schema version.
pub const SETTINGS_SCHEMA_VERSION: u32 = 1;

/// Default neutral graphite teal accent colour.
pub const DEFAULT_ACCENT_HEX: &str = "#35b5b0";

/// Minimum supported UI scale multiplier.
pub const MIN_UI_SCALE: f32 = 0.75;

/// Maximum supported UI scale multiplier.
pub const MAX_UI_SCALE: f32 = 2.0;

/// Default UI scale multiplier.
pub const DEFAULT_UI_SCALE: f32 = 1.0;

/// Maximum allowed nesting depth for a workspace layout tree.
pub const MAX_LAYOUT_DEPTH: usize = 16;

/// Maximum allowed total nodes in a workspace layout tree.
pub const MAX_LAYOUT_NODES: usize = 64;

/// Maximum allowed children in a single split or tab container.
pub const MAX_LAYOUT_CHILDREN: usize = 16;

/// Default autosave interval in seconds (`0` disables autosave).
pub const DEFAULT_AUTOSAVE_INTERVAL_SECS: u32 = 60;

/// Minimum non-zero autosave interval in seconds.
pub const MIN_AUTOSAVE_INTERVAL_SECS: u32 = 10;

/// Maximum autosave interval in seconds (1 hour).
pub const MAX_AUTOSAVE_INTERVAL_SECS: u32 = 3600;

/// Default number of rolling autosave versions retained per project.
pub const DEFAULT_AUTOSAVE_VERSIONS: u32 = 5;

/// Minimum rolling autosave versions retained per project.
pub const MIN_AUTOSAVE_VERSIONS: u32 = 1;

/// Maximum rolling autosave versions retained per project.
pub const MAX_AUTOSAVE_VERSIONS: u32 = 50;

/// Maximum recent project paths remembered in settings.
pub const MAX_RECENT_PROJECTS: usize = 10;

/// Default disk cache limit for generated media thumbnails in MiB.
pub const DEFAULT_THUMBNAIL_CACHE_MB: u32 = 256;

/// Minimum allowed thumbnail cache limit in MiB.
pub const MIN_THUMBNAIL_CACHE_MB: u32 = 16;

/// Maximum allowed thumbnail cache limit in MiB (4 GiB).
pub const MAX_THUMBNAIL_CACHE_MB: u32 = 4096;

/// Theme polarity preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemeMode {
    /// Human-readable label for UI display.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        }
    }

    /// All supported theme modes in display order.
    pub const ALL: [Self; 3] = [Self::Dark, Self::Light, Self::System];
}

/// Curated studio surface theme applied across the entire editor (Dark and Light variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorTheme {
    /// Achromatic machined graphite — zero colour cast for grading.
    #[default]
    Titanium,
    /// Warm studio stone inspired by colour-suite hardware.
    Basalt,
    /// Quiet botanical charcoal with low eye fatigue.
    Spruce,
    /// Velvety indigo-slate dark and crisp arctic paper light.
    Ink,
}

impl EditorTheme {
    /// Human-readable label for UI display.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Titanium => "Titanium",
            Self::Basalt => "Basalt",
            Self::Spruce => "Spruce",
            Self::Ink => "Midnight Ink",
        }
    }

    /// Short description shown in tooltips/search.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Titanium => "Achromatic machined graphite",
            Self::Basalt => "Warm studio stone",
            Self::Spruce => "Quiet botanical charcoal",
            Self::Ink => "Velvety indigo-slate",
        }
    }

    /// All supported editor themes in display order.
    pub const ALL: [Self; 4] = [Self::Titanium, Self::Basalt, Self::Spruce, Self::Ink];
}

/// Validated `#rrggbb` accent colour stored as normalized lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccentColor {
    hex: String,
    rgb: (u8, u8, u8),
}

impl AccentColor {
    /// Parses and validates a `#RRGGBB` hex colour string (case-insensitive, surrounding whitespace trimmed).
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidAccentColor`] if `raw` is not `#` followed by 6 ASCII hex digits.
    pub fn parse(raw: &str) -> Result<Self, CoreError> {
        let trimmed = raw.trim();
        let Some(digits) = trimmed.strip_prefix('#') else {
            return Err(CoreError::InvalidAccentColor(trimmed.to_owned()));
        };
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(CoreError::InvalidAccentColor(trimmed.to_owned()));
        }
        let r = u8::from_str_radix(&digits[0..2], 16)
            .map_err(|_| CoreError::InvalidAccentColor(trimmed.to_owned()))?;
        let g = u8::from_str_radix(&digits[2..4], 16)
            .map_err(|_| CoreError::InvalidAccentColor(trimmed.to_owned()))?;
        let b = u8::from_str_radix(&digits[4..6], 16)
            .map_err(|_| CoreError::InvalidAccentColor(trimmed.to_owned()))?;
        let hex = format!("#{r:02x}{g:02x}{b:02x}");
        Ok(Self {
            hex,
            rgb: (r, g, b),
        })
    }

    /// Creates an [`AccentColor`] directly from RGB bytes.
    #[must_use]
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            hex: format!("#{r:02x}{g:02x}{b:02x}"),
            rgb: (r, g, b),
        }
    }

    /// Returns the normalized lowercase `#rrggbb` string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.hex
    }

    /// Returns the `(r, g, b)` byte components.
    #[must_use]
    pub const fn rgb(&self) -> (u8, u8, u8) {
        self.rgb
    }

    /// Returns whether this colour matches the default neutral graphite teal accent.
    #[must_use]
    pub const fn is_default(&self) -> bool {
        self.rgb.0 == 53 && self.rgb.1 == 181 && self.rgb.2 == 176
    }
}

impl Default for AccentColor {
    fn default() -> Self {
        Self::from_rgb(53, 181, 176)
    }
}

impl Serialize for AccentColor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.hex)
    }
}

impl<'de> Deserialize<'de> for AccentColor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

/// Stable identifiers for dockable workspace panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelId {
    Media,
    Viewer,
    Inspector,
    History,
    Timeline,
}

impl PanelId {
    /// Every workspace panel that must appear in a valid layout.
    pub const ALL: [Self; 5] = [
        Self::Media,
        Self::Viewer,
        Self::Inspector,
        Self::History,
        Self::Timeline,
    ];

    /// Human-readable panel title.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Media => "Media",
            Self::Viewer => "Viewer",
            Self::Inspector => "Inspector",
            Self::History => "History",
            Self::Timeline => "Timeline",
        }
    }
}

/// Split direction for a linear layout container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutAxis {
    Horizontal,
    Vertical,
}

/// Framework-independent recursive description of the dockable workspace layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LayoutNode {
    /// A single workspace panel leaf.
    Pane { panel: PanelId },
    /// A linear horizontal or vertical split with relative positive shares per child.
    Split {
        axis: LayoutAxis,
        shares: Vec<f32>,
        children: Vec<LayoutNode>,
    },
    /// A tabbed stack of panels/subtrees.
    Tabs {
        children: Vec<LayoutNode>,
        #[serde(default)]
        active: usize,
    },
}

impl LayoutNode {
    /// Returns the default workspace layout:
    /// top row `Media | Viewer | Tabs(Inspector, History)`, bottom row `Timeline`.
    #[must_use]
    pub fn default_workspace() -> Self {
        Self::Split {
            axis: LayoutAxis::Vertical,
            shares: vec![0.69, 0.31],
            children: vec![
                Self::Split {
                    axis: LayoutAxis::Horizontal,
                    shares: vec![0.20, 0.60, 0.20],
                    children: vec![
                        Self::Pane {
                            panel: PanelId::Media,
                        },
                        Self::Pane {
                            panel: PanelId::Viewer,
                        },
                        Self::Tabs {
                            children: vec![
                                Self::Pane {
                                    panel: PanelId::Inspector,
                                },
                                Self::Pane {
                                    panel: PanelId::History,
                                },
                            ],
                            active: 0,
                        },
                    ],
                },
                Self::Pane {
                    panel: PanelId::Timeline,
                },
            ],
        }
    }

    /// Migrates a persisted legacy layout missing newly added panels (like `History`) by
    /// inserting `History` as a tab alongside `Inspector`. Returns `true` if modified.
    pub fn migrate_missing_panels(&mut self) -> bool {
        let mut seen = BTreeSet::new();
        self.collect_panels(&mut seen);
        if !seen.contains(&PanelId::History) {
            if self.insert_history_beside_inspector() {
                return true;
            }
            let existing = std::mem::replace(
                self,
                Self::Pane {
                    panel: PanelId::History,
                },
            );
            *self = Self::Tabs {
                children: vec![
                    existing,
                    Self::Pane {
                        panel: PanelId::History,
                    },
                ],
                active: 0,
            };
            return true;
        }
        false
    }

    fn collect_panels(&self, seen: &mut BTreeSet<PanelId>) {
        match self {
            Self::Pane { panel } => {
                seen.insert(*panel);
            }
            Self::Split { children, .. } | Self::Tabs { children, .. } => {
                for child in children {
                    child.collect_panels(seen);
                }
            }
        }
    }

    fn insert_history_beside_inspector(&mut self) -> bool {
        match self {
            Self::Pane {
                panel: PanelId::Inspector,
            } => {
                *self = Self::Tabs {
                    children: vec![
                        Self::Pane {
                            panel: PanelId::Inspector,
                        },
                        Self::Pane {
                            panel: PanelId::History,
                        },
                    ],
                    active: 0,
                };
                true
            }
            Self::Pane { .. } => false,
            Self::Tabs { children, .. } => {
                if children.iter().any(|c| {
                    matches!(
                        c,
                        Self::Pane {
                            panel: PanelId::Inspector
                        }
                    )
                }) {
                    children.push(Self::Pane {
                        panel: PanelId::History,
                    });
                    return true;
                }
                children
                    .iter_mut()
                    .any(Self::insert_history_beside_inspector)
            }
            Self::Split { children, .. } => children
                .iter_mut()
                .any(Self::insert_history_beside_inspector),
        }
    }

    /// Validates tree depth, node count, share values, active tab indices,
    /// and guarantees every [`PanelId`] appears exactly once.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidLayout`] if any invariant is violated.
    pub fn validate(&self) -> Result<(), CoreError> {
        let mut node_count = 0_usize;
        let mut seen_panels = BTreeSet::new();
        self.validate_recursive(1, &mut node_count, &mut seen_panels)?;

        for panel in PanelId::ALL {
            if !seen_panels.contains(&panel) {
                return Err(CoreError::InvalidLayout(format!(
                    "missing required panel '{}'",
                    panel.display_name()
                )));
            }
        }
        Ok(())
    }

    fn validate_recursive(
        &self,
        depth: usize,
        node_count: &mut usize,
        seen_panels: &mut BTreeSet<PanelId>,
    ) -> Result<(), CoreError> {
        if depth > MAX_LAYOUT_DEPTH {
            return Err(CoreError::InvalidLayout(format!(
                "layout nesting depth exceeds maximum of {MAX_LAYOUT_DEPTH}"
            )));
        }
        *node_count = node_count
            .checked_add(1)
            .ok_or_else(|| CoreError::InvalidLayout("layout node count overflowed".into()))?;
        if *node_count > MAX_LAYOUT_NODES {
            return Err(CoreError::InvalidLayout(format!(
                "layout node count exceeds maximum of {MAX_LAYOUT_NODES}"
            )));
        }

        match self {
            Self::Pane { panel } => {
                if !seen_panels.insert(*panel) {
                    return Err(CoreError::InvalidLayout(format!(
                        "duplicate panel '{}'",
                        panel.display_name()
                    )));
                }
                Ok(())
            }
            Self::Split {
                shares, children, ..
            } => {
                if children.is_empty() {
                    return Err(CoreError::InvalidLayout(
                        "split container must have at least one child".into(),
                    ));
                }
                if children.len() > MAX_LAYOUT_CHILDREN {
                    return Err(CoreError::InvalidLayout(format!(
                        "split container exceeds maximum of {MAX_LAYOUT_CHILDREN} children"
                    )));
                }
                if shares.len() != children.len() {
                    return Err(CoreError::InvalidLayout(format!(
                        "split shares count ({}) must match children count ({})",
                        shares.len(),
                        children.len()
                    )));
                }
                let mut share_sum = 0.0_f32;
                for share in shares {
                    if !share.is_finite() || *share <= 0.0 {
                        return Err(CoreError::InvalidLayout(format!(
                            "split share {share} must be finite and greater than zero"
                        )));
                    }
                    share_sum += *share;
                }
                if !share_sum.is_finite() || share_sum <= 0.0 {
                    return Err(CoreError::InvalidLayout(
                        "sum of split shares must be finite and greater than zero".into(),
                    ));
                }
                for child in children {
                    child.validate_recursive(depth + 1, node_count, seen_panels)?;
                }
                Ok(())
            }
            Self::Tabs { children, active } => {
                if children.is_empty() {
                    return Err(CoreError::InvalidLayout(
                        "tabs container must have at least one child".into(),
                    ));
                }
                if children.len() > MAX_LAYOUT_CHILDREN {
                    return Err(CoreError::InvalidLayout(format!(
                        "tabs container exceeds maximum of {MAX_LAYOUT_CHILDREN} children"
                    )));
                }
                if *active >= children.len() {
                    return Err(CoreError::InvalidLayout(format!(
                        "active tab index {active} is out of bounds for {} tabs",
                        children.len()
                    )));
                }
                for child in children {
                    child.validate_recursive(depth + 1, node_count, seen_panels)?;
                }
                Ok(())
            }
        }
    }

    /// Returns whether two layouts are structurally identical with shares equal within `epsilon`.
    #[must_use]
    pub fn approx_eq(&self, other: &Self, epsilon: f32) -> bool {
        match (self, other) {
            (Self::Pane { panel: a }, Self::Pane { panel: b }) => a == b,
            (
                Self::Split {
                    axis: axis_a,
                    shares: shares_a,
                    children: children_a,
                },
                Self::Split {
                    axis: axis_b,
                    shares: shares_b,
                    children: children_b,
                },
            ) => {
                axis_a == axis_b
                    && shares_a.len() == shares_b.len()
                    && children_a.len() == children_b.len()
                    && shares_a
                        .iter()
                        .zip(shares_b.iter())
                        .all(|(sa, sb)| (sa - sb).abs() <= epsilon)
                    && children_a
                        .iter()
                        .zip(children_b.iter())
                        .all(|(ca, cb)| ca.approx_eq(cb, epsilon))
            }
            (
                Self::Tabs {
                    children: children_a,
                    active: active_a,
                },
                Self::Tabs {
                    children: children_b,
                    active: active_b,
                },
            ) => {
                active_a == active_b
                    && children_a.len() == children_b.len()
                    && children_a
                        .iter()
                        .zip(children_b.iter())
                        .all(|(ca, cb)| ca.approx_eq(cb, epsilon))
            }
            _ => false,
        }
    }
}

impl Default for LayoutNode {
    fn default() -> Self {
        Self::default_workspace()
    }
}

/// Validates a UI scale multiplier.
///
/// # Errors
/// Returns [`CoreError::InvalidSettings`] if `scale` is non-finite or outside `[MIN_UI_SCALE, MAX_UI_SCALE]`.
pub fn validate_ui_scale(scale: f32) -> Result<f32, CoreError> {
    if !scale.is_finite() || !(MIN_UI_SCALE..=MAX_UI_SCALE).contains(&scale) {
        return Err(CoreError::InvalidSettings(format!(
            "ui_scale {scale} must be finite and in {MIN_UI_SCALE}..={MAX_UI_SCALE}"
        )));
    }
    Ok(scale)
}

/// Versioned user settings persisted across restarts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema_version: u32,
    pub theme: ThemeMode,
    #[serde(default)]
    pub editor_theme: EditorTheme,
    pub accent_color: AccentColor,
    pub ui_scale: f32,
    pub layout: LayoutNode,
    /// User keyboard shortcut overrides keyed by command ID (`None` explicitly unbinds).
    #[serde(default)]
    pub shortcuts: BTreeMap<String, Option<String>>,
    /// Autosave interval in seconds (`0` = disabled, otherwise `10..=3600`).
    #[serde(default = "default_autosave_interval")]
    pub autosave_interval_secs: u32,
    /// Number of rolling autosave snapshots retained per project (`1..=50`).
    #[serde(default = "default_autosave_versions")]
    pub autosave_versions_to_keep: u32,
    /// Most-recently-opened project file paths (newest first, capped at `MAX_RECENT_PROJECTS`).
    #[serde(default)]
    pub recent_projects: Vec<String>,
    /// Maximum disk space allocated to cached media thumbnails in MiB (`16..=4096`).
    #[serde(default = "default_thumbnail_cache_mb")]
    pub thumbnail_cache_mb: u32,
    /// Video preview decode resolution (`full`, `half`, or `quarter`).
    #[serde(default)]
    pub playback_resolution: PlaybackResolution,
}

const fn default_autosave_interval() -> u32 {
    DEFAULT_AUTOSAVE_INTERVAL_SECS
}

const fn default_autosave_versions() -> u32 {
    DEFAULT_AUTOSAVE_VERSIONS
}

const fn default_thumbnail_cache_mb() -> u32 {
    DEFAULT_THUMBNAIL_CACHE_MB
}

/// Validates thumbnail cache limit in MiB (`16..=4096`).
///
/// # Errors
/// Returns [`CoreError::InvalidSettings`] if outside allowed bounds.
pub fn validate_thumbnail_cache_mb(mb: u32) -> Result<u32, CoreError> {
    if !(MIN_THUMBNAIL_CACHE_MB..=MAX_THUMBNAIL_CACHE_MB).contains(&mb) {
        return Err(CoreError::InvalidSettings(format!(
            "thumbnail_cache_mb {mb} must be in {MIN_THUMBNAIL_CACHE_MB}..={MAX_THUMBNAIL_CACHE_MB}"
        )));
    }
    Ok(mb)
}

/// Validates an autosave interval in seconds (`0` = off, or `10..=3600`).
///
/// # Errors
/// Returns [`CoreError::InvalidSettings`] if outside allowed bounds.
pub fn validate_autosave_interval(secs: u32) -> Result<u32, CoreError> {
    if secs != 0 && !(MIN_AUTOSAVE_INTERVAL_SECS..=MAX_AUTOSAVE_INTERVAL_SECS).contains(&secs) {
        return Err(CoreError::InvalidSettings(format!(
            "autosave_interval_secs {secs} must be 0 (off) or in {MIN_AUTOSAVE_INTERVAL_SECS}..={MAX_AUTOSAVE_INTERVAL_SECS}"
        )));
    }
    Ok(secs)
}

/// Validates the number of rolling autosave versions to keep (`1..=50`).
///
/// # Errors
/// Returns [`CoreError::InvalidSettings`] if outside allowed bounds.
pub fn validate_autosave_versions(count: u32) -> Result<u32, CoreError> {
    if !(MIN_AUTOSAVE_VERSIONS..=MAX_AUTOSAVE_VERSIONS).contains(&count) {
        return Err(CoreError::InvalidSettings(format!(
            "autosave_versions_to_keep {count} must be in {MIN_AUTOSAVE_VERSIONS}..={MAX_AUTOSAVE_VERSIONS}"
        )));
    }
    Ok(count)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            theme: ThemeMode::default(),
            editor_theme: EditorTheme::default(),
            accent_color: AccentColor::default(),
            ui_scale: DEFAULT_UI_SCALE,
            layout: LayoutNode::default_workspace(),
            shortcuts: BTreeMap::new(),
            autosave_interval_secs: DEFAULT_AUTOSAVE_INTERVAL_SECS,
            autosave_versions_to_keep: DEFAULT_AUTOSAVE_VERSIONS,
            recent_projects: Vec::new(),
            thumbnail_cache_mb: DEFAULT_THUMBNAIL_CACHE_MB,
            playback_resolution: PlaybackResolution::default(),
        }
    }
}

impl Settings {
    /// Validates schema version, UI scale, workspace layout, shortcut overrides, and autosave bounds.
    ///
    /// # Errors
    /// Returns [`CoreError`] if any setting is invalid or the schema version is unsupported.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.schema_version != SETTINGS_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                found: self.schema_version,
                supported: SETTINGS_SCHEMA_VERSION,
            });
        }
        validate_ui_scale(self.ui_scale)?;
        self.layout.validate()?;
        validate_shortcut_overrides(&self.shortcuts)?;
        validate_autosave_interval(self.autosave_interval_secs)?;
        validate_autosave_versions(self.autosave_versions_to_keep)?;
        validate_thumbnail_cache_mb(self.thumbnail_cache_mb)?;
        if self.recent_projects.len() > MAX_RECENT_PROJECTS {
            return Err(CoreError::InvalidSettings(format!(
                "recent_projects exceeds max of {MAX_RECENT_PROJECTS}"
            )));
        }
        Ok(())
    }

    /// Returns a copy with an updated theme mode.
    #[must_use]
    pub fn with_theme(&self, theme: ThemeMode) -> Self {
        let mut next = self.clone();
        next.theme = theme;
        next
    }

    /// Returns a copy with an updated studio editor theme.
    #[must_use]
    pub fn with_editor_theme(&self, editor_theme: EditorTheme) -> Self {
        let mut next = self.clone();
        next.editor_theme = editor_theme;
        next
    }

    /// Returns a copy with an updated accent colour.
    #[must_use]
    pub fn with_accent_color(&self, accent_color: AccentColor) -> Self {
        let mut next = self.clone();
        next.accent_color = accent_color;
        next
    }

    /// Returns a copy with a validated UI scale multiplier.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidSettings`] if `ui_scale` is out of bounds or non-finite.
    pub fn with_ui_scale(&self, ui_scale: f32) -> Result<Self, CoreError> {
        let validated = validate_ui_scale(ui_scale)?;
        let mut next = self.clone();
        next.ui_scale = validated;
        Ok(next)
    }

    /// Returns a copy with a validated workspace layout.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidLayout`] if `layout` violates invariants.
    pub fn with_layout(&self, layout: LayoutNode) -> Result<Self, CoreError> {
        layout.validate()?;
        let mut next = self.clone();
        next.layout = layout;
        Ok(next)
    }

    /// Returns a copy with validated shortcut overrides.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidShortcut`] if any override key or binding is invalid.
    pub fn with_shortcuts(
        &self,
        shortcuts: BTreeMap<String, Option<String>>,
    ) -> Result<Self, CoreError> {
        validate_shortcut_overrides(&shortcuts)?;
        let mut next = self.clone();
        next.shortcuts = shortcuts;
        Ok(next)
    }

    /// Returns a copy with a validated autosave interval in seconds.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidSettings`] if outside allowed bounds.
    pub fn with_autosave_interval(&self, secs: u32) -> Result<Self, CoreError> {
        let validated = validate_autosave_interval(secs)?;
        let mut next = self.clone();
        next.autosave_interval_secs = validated;
        Ok(next)
    }

    /// Returns a copy with a validated rolling autosave version cap.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidSettings`] if outside allowed bounds.
    pub fn with_autosave_versions(&self, count: u32) -> Result<Self, CoreError> {
        let validated = validate_autosave_versions(count)?;
        let mut next = self.clone();
        next.autosave_versions_to_keep = validated;
        Ok(next)
    }

    /// Moves `path` to the front of `recent_projects`, deduplicating and capping at `MAX_RECENT_PROJECTS`.
    #[must_use]
    pub fn with_recent_project_pushed(&self, path: &str) -> Self {
        let trimmed = path.trim();
        let mut next = self.clone();
        if trimmed.is_empty() {
            return next;
        }
        next.recent_projects.retain(|existing| existing != trimmed);
        next.recent_projects.insert(0, trimmed.to_owned());
        next.recent_projects.truncate(MAX_RECENT_PROJECTS);
        next
    }

    /// Clears the recent projects list.
    #[must_use]
    pub fn with_recent_projects_cleared(&self) -> Self {
        let mut next = self.clone();
        next.recent_projects.clear();
        next
    }

    /// Returns a copy with a validated thumbnail cache cap in MiB.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidSettings`] if outside allowed bounds.
    pub fn with_thumbnail_cache_mb(&self, mb: u32) -> Result<Self, CoreError> {
        let validated = validate_thumbnail_cache_mb(mb)?;
        let mut next = self.clone();
        next.thumbnail_cache_mb = validated;
        Ok(next)
    }

    /// Returns a copy with an updated playback resolution setting.
    #[must_use]
    pub fn with_playback_resolution(&self, resolution: PlaybackResolution) -> Self {
        let mut next = self.clone();
        next.playback_resolution = resolution;
        next
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_valid_and_roundtrip_json() {
        let settings = Settings::default();
        assert!(settings.validate().is_ok());
        assert_eq!(settings.schema_version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(settings.theme, ThemeMode::Dark);
        assert_eq!(settings.editor_theme, EditorTheme::Titanium);
        assert_eq!(settings.accent_color.as_str(), DEFAULT_ACCENT_HEX);
        assert!((settings.ui_scale - 1.0).abs() < f32::EPSILON);

        let json = serde_json::to_string_pretty(&settings).unwrap();
        let decoded: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, settings);
        assert!(decoded.validate().is_ok());
    }

    #[test]
    fn accent_color_parses_and_rejects_bad_hex() {
        let parsed = AccentColor::parse("  #3B82F6 ").unwrap();
        assert_eq!(parsed.as_str(), "#3b82f6");
        assert_eq!(parsed.rgb(), (0x3b, 0x82, 0xf6));
        assert!(!parsed.is_default());
        assert!(AccentColor::default().is_default());

        for bad in ["", "3b82f6", "#fff", "#zzzzzz", "#1234567", "#12345"] {
            assert!(
                AccentColor::parse(bad).is_err(),
                "expected failure for {bad:?}"
            );
            let json = format!(r#""{bad}""#);
            assert!(serde_json::from_str::<AccentColor>(&json).is_err());
        }
    }

    #[test]
    fn ui_scale_validation_enforces_bounds_and_finiteness() {
        assert!(validate_ui_scale(0.75).is_ok());
        assert!(validate_ui_scale(1.0).is_ok());
        assert!(validate_ui_scale(2.0).is_ok());

        for bad in [
            0.5,
            0.74,
            2.01,
            5.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert!(
                validate_ui_scale(bad).is_err(),
                "expected failure for {bad}"
            );
        }
    }

    #[test]
    fn layout_validation_rejects_missing_duplicate_bad_shares_and_deep_trees() {
        let missing = LayoutNode::Pane {
            panel: PanelId::Viewer,
        };
        assert!(missing.validate().is_err());

        let duplicate = LayoutNode::Tabs {
            children: vec![
                LayoutNode::Pane {
                    panel: PanelId::Media,
                },
                LayoutNode::Pane {
                    panel: PanelId::Media,
                },
                LayoutNode::Pane {
                    panel: PanelId::Viewer,
                },
                LayoutNode::Pane {
                    panel: PanelId::Inspector,
                },
                LayoutNode::Pane {
                    panel: PanelId::Timeline,
                },
            ],
            active: 0,
        };
        assert!(duplicate.validate().is_err());

        let bad_shares = LayoutNode::Split {
            axis: LayoutAxis::Horizontal,
            shares: vec![1.0, 0.0, 1.0, 1.0],
            children: PanelId::ALL
                .iter()
                .map(|panel| LayoutNode::Pane { panel: *panel })
                .collect(),
        };
        assert!(bad_shares.validate().is_err());

        let overflow_shares = LayoutNode::Split {
            axis: LayoutAxis::Horizontal,
            shares: vec![f32::MAX, f32::MAX, 1.0, 1.0],
            children: PanelId::ALL
                .iter()
                .map(|panel| LayoutNode::Pane { panel: *panel })
                .collect(),
        };
        assert!(overflow_shares.validate().is_err());

        let bad_active = LayoutNode::Tabs {
            children: PanelId::ALL
                .iter()
                .map(|panel| LayoutNode::Pane { panel: *panel })
                .collect(),
            active: 5,
        };
        assert!(bad_active.validate().is_err());

        let mut deep = LayoutNode::Pane {
            panel: PanelId::Viewer,
        };
        for _ in 0..=MAX_LAYOUT_DEPTH {
            deep = LayoutNode::Tabs {
                children: vec![deep],
                active: 0,
            };
        }
        assert!(deep.validate().is_err());
    }

    #[test]
    fn settings_rejects_unknown_fields_and_wrong_schema_version() {
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value["unknown_key"] = serde_json::json!(true);
        assert!(serde_json::from_value::<Settings>(value).is_err());

        let wrong = Settings {
            schema_version: SETTINGS_SCHEMA_VERSION + 1,
            ..Default::default()
        };
        assert!(matches!(
            wrong.validate(),
            Err(CoreError::UnsupportedSchemaVersion { .. })
        ));
    }

    #[test]
    fn layout_approx_eq_ignores_tiny_float_jitter() {
        let a = LayoutNode::default_workspace();
        let b = LayoutNode::Split {
            axis: LayoutAxis::Vertical,
            shares: vec![0.6904, 0.3096],
            children: vec![
                LayoutNode::Split {
                    axis: LayoutAxis::Horizontal,
                    shares: vec![0.2002, 0.5998, 0.2],
                    children: vec![
                        LayoutNode::Pane {
                            panel: PanelId::Media,
                        },
                        LayoutNode::Pane {
                            panel: PanelId::Viewer,
                        },
                        LayoutNode::Tabs {
                            children: vec![
                                LayoutNode::Pane {
                                    panel: PanelId::Inspector,
                                },
                                LayoutNode::Pane {
                                    panel: PanelId::History,
                                },
                            ],
                            active: 0,
                        },
                    ],
                },
                LayoutNode::Pane {
                    panel: PanelId::Timeline,
                },
            ],
        };
        assert!(a.approx_eq(&b, 0.001));
        assert!(!a.approx_eq(&b, 0.0001));
    }

    #[test]
    fn legacy_four_panel_layout_migrates_history_beside_inspector() {
        let mut legacy = LayoutNode::Split {
            axis: LayoutAxis::Vertical,
            shares: vec![0.69, 0.31],
            children: vec![
                LayoutNode::Split {
                    axis: LayoutAxis::Horizontal,
                    shares: vec![0.20, 0.60, 0.20],
                    children: vec![
                        LayoutNode::Pane {
                            panel: PanelId::Media,
                        },
                        LayoutNode::Pane {
                            panel: PanelId::Viewer,
                        },
                        LayoutNode::Pane {
                            panel: PanelId::Inspector,
                        },
                    ],
                },
                LayoutNode::Pane {
                    panel: PanelId::Timeline,
                },
            ],
        };
        assert!(legacy.validate().is_err());
        assert!(legacy.migrate_missing_panels());
        assert!(legacy.validate().is_ok());
        assert!(!legacy.migrate_missing_panels());
    }
}
