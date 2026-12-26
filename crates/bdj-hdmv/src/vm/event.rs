//! What the VM reports: events, trace records, errors and run outcomes.

/// Something the VM did that the player or the menu controller must act on.
/// Events come out of [`super::HdmvVm::poll`] in execution order, and later
/// commands have not run yet when one is returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HdmvEvent {
    JumpTitle { title: u32 },
    CallTitle { title: u32 },
    JumpObject { object: u32 },
    CallObject { object: u32 },
    /// A called object returned to its caller.
    Resume,
    /// A title resolved to a BD-J object.
    LandedBdjo { title: u32, bdjo_name: String },
    /// Open a playlist. The object waits for [`super::HdmvVm::resume_after_playlist`].
    PlayPl { pl_ref: u32, playitem: Option<u32>, mark: Option<u32> },
    /// Reopen the playlist that a call interrupted, at the position the
    /// restored PSR6-8 give.
    ResumePlaylist,
    /// A button ended the playlist; the object continues.
    TerminatePlaylist,
    LinkPlayItem(u32),
    LinkMark(u32),
    SetButtonPage(ButtonPage),
    EnableButton(u16),
    DisableButton(u16),
    PopupOff,
    Still(bool),
    /// The movie object ran off its end.
    End,
    /// The button command list finished.
    ButtonEnd,
}

/// Operands of `SET_BUTTON_PAGE` issued by a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonPage {
    pub page: Option<u8>,
    pub button: Option<u16>,
    pub skip_out_effects: bool,
}

/// One recorded observation, in execution order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HdmvTrace {
    WritePsr { reg: u32, value: u32 },
    JumpObject { object: u32 },
    JumpTitle { title: u32 },
    CallTitle { title: u32 },
    CallObject { object: u32 },
    /// An executed command with its raw operand words. `object` is `None` for
    /// button commands.
    Step { object: Option<usize>, pc: usize, dst: u32, src: u32 },
    /// A SET command changed an operand, as `(old, new)`.
    OperandChanged { dst: Option<(u32, u32)>, src: Option<(u32, u32)> },
}

/// VM failures. Anomalies that real players tolerate are complaints
/// ([`super::HdmvVm::crit`]) instead.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HdmvVmError {
    /// A command outside the instruction set. It was skipped, so polling again
    /// continues after it.
    #[error("hdmv: unsupported command group {group} subgroup {subgroup} opt {opt} in {} at pc {pc}", program_name(*.object))]
    UnsupportedCommand { group: u8, subgroup: u8, opt: u8, object: Option<usize>, pc: usize },
    #[error("hdmv: infinite program, terminated after {steps} instructions")]
    InfiniteProgram { steps: u64 },
    #[error("hdmv: resume without a suspended playlist")]
    NotPlayingPlaylist,
    #[error("hdmv: no object selected")]
    NoObjectSelected,
    #[error("hdmv: index has no first play (empty HDMV ref)")]
    MissingFirstPlay,
    #[error("hdmv: index has no top menu (empty HDMV ref)")]
    MissingTopMenu,
    #[error("hdmv: index has no title {title}")]
    MissingTitle { title: u32 },
}

fn program_name(object: Option<usize>) -> String {
    object.map_or("button commands".into(), |o| format!("object {o}"))
}

/// How a [`super::HdmvVm::run`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HdmvRunOutcome {
    LandedBdjo { title: u32, bdjo_name: String },
    SuspendedAtPlaylist { pl_ref: u32 },
    Terminated,
}
