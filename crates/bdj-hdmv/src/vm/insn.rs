//! Instruction encoding: group, sub-group and option numbers.

pub const GROUP_BRANCH: u8 = 0;
pub const GROUP_COMPARE: u8 = 1;
pub const GROUP_SET: u8 = 2;

pub const BRANCH_GOTO: u8 = 0;
pub const BRANCH_JUMP: u8 = 1;
pub const BRANCH_PLAY: u8 = 2;

pub const NOP: u8 = 0;
pub const GOTO: u8 = 1;
pub const BREAK: u8 = 2;

pub const JUMP_OBJECT: u8 = 0;
pub const JUMP_TITLE: u8 = 1;
pub const CALL_OBJECT: u8 = 2;
pub const CALL_TITLE: u8 = 3;
pub const RESUME: u8 = 4;

pub const PLAY_PL: u8 = 0;
pub const PLAY_PL_PI: u8 = 1;
pub const PLAY_PL_PM: u8 = 2;
pub const TERMINATE_PL: u8 = 3;
pub const LINK_PI: u8 = 4;
pub const LINK_MK: u8 = 5;

pub const BC: u8 = 1;
pub const EQ: u8 = 2;
pub const NE: u8 = 3;
pub const GE: u8 = 4;
pub const GT: u8 = 5;
pub const LE: u8 = 6;
pub const LT: u8 = 7;

pub const SET_SET: u8 = 0;
pub const SET_SYSTEM: u8 = 1;

pub const MOVE: u8 = 0x01;
pub const SWAP: u8 = 0x02;
pub const ADD: u8 = 0x03;
pub const SUB: u8 = 0x04;
pub const MUL: u8 = 0x05;
pub const DIV: u8 = 0x06;
pub const MOD: u8 = 0x07;
pub const RND: u8 = 0x08;
pub const AND: u8 = 0x09;
pub const OR: u8 = 0x0a;
pub const XOR: u8 = 0x0b;
pub const BITSET: u8 = 0x0c;
pub const BITCLR: u8 = 0x0d;
pub const SHL: u8 = 0x0e;
pub const SHR: u8 = 0x0f;

pub const SET_STREAM: u8 = 0x01;
pub const SET_NV_TIMER: u8 = 0x02;
pub const SET_BUTTON_PAGE: u8 = 0x03;
pub const ENABLE_BUTTON: u8 = 0x04;
pub const DISABLE_BUTTON: u8 = 0x05;
pub const SET_SEC_STREAM: u8 = 0x06;
pub const POPUP_OFF: u8 = 0x07;
pub const STILL_ON: u8 = 0x08;
pub const STILL_OFF: u8 = 0x09;
pub const SET_OUTPUT_MODE: u8 = 0x0a;
pub const SET_STREAM_SS: u8 = 0x0b;
/// Undocumented; seen on UHD discs, where it sets PSR103.
pub const SET_PSR103: u8 = 0x10;
