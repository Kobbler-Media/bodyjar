//! Command assembler.

use bdj_disc::bdmv::HdmvCommand;
use bdj_hdmv::vm::insn::*;

#[derive(Clone, Copy)]
pub enum Op {
    Nil,
    Imm(u32),
    Gpr(u32),
    Psr(u32),
}
use Op::{Gpr, Imm};

fn build(group: u8, subgroup: u8, opt: u8, dst: Op, src: Op) -> HdmvCommand {
    let word = |op| match op {
        Op::Nil => (0, false),
        Imm(v) => (v, true),
        Gpr(n) => (n, false),
        Op::Psr(n) => (0x8000_0000 | n, false),
    };
    let ((dst_word, dst_is_value), (src_word, src_is_value)) = (word(dst), word(src));
    let operand_count = [dst, src].iter().filter(|o| !matches!(o, Op::Nil)).count() as u8;
    let for_group = |g| if group == g { opt } else { 0 };
    HdmvCommand {
        operand_count,
        group,
        subgroup,
        dst_is_value,
        src_is_value,
        branch: for_group(GROUP_BRANCH),
        compare: for_group(GROUP_COMPARE),
        set: for_group(GROUP_SET),
        dst: dst_word,
        src: src_word,
    }
}

pub fn encode(c: &HdmvCommand) -> [u8; 12] {
    let mut out = [0; 12];
    out[0] = c.operand_count << 5 | c.group << 3 | c.subgroup;
    out[1] = u8::from(c.dst_is_value) << 7 | u8::from(c.src_is_value) << 6 | c.branch;
    out[2] = c.compare;
    out[3] = c.set;
    out[4..8].copy_from_slice(&c.dst.to_be_bytes());
    out[8..].copy_from_slice(&c.src.to_be_bytes());
    out
}

pub fn goto(pc: u32) -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_GOTO, GOTO, Imm(pc), Op::Nil)
}
pub fn brk() -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_GOTO, BREAK, Op::Nil, Op::Nil)
}
pub fn jump(opt: u8, target: u32) -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_JUMP, opt, Imm(target), Op::Nil)
}
pub fn resume() -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_JUMP, RESUME, Op::Nil, Op::Nil)
}
pub fn play(playlist: u32) -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_PLAY, PLAY_PL, Imm(playlist), Op::Nil)
}
pub fn play_at(opt: u8, playlist: u32, at: u32) -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_PLAY, opt, Imm(playlist), Imm(at))
}
pub fn link(opt: u8, at: u32) -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_PLAY, opt, Imm(at), Op::Nil)
}
pub fn terminate() -> HdmvCommand {
    build(GROUP_BRANCH, BRANCH_PLAY, TERMINATE_PL, Op::Nil, Op::Nil)
}
pub fn compare(opt: u8, dst: Op, src: Op) -> HdmvCommand {
    build(GROUP_COMPARE, 0, opt, dst, src)
}
pub fn set(opt: u8, dst: Op, src: Op) -> HdmvCommand {
    build(GROUP_SET, SET_SET, opt, dst, src)
}
pub fn mov(reg: u32, value: u32) -> HdmvCommand {
    set(MOVE, Gpr(reg), Imm(value))
}
pub fn system(opt: u8, dst: Op, src: Op) -> HdmvCommand {
    build(GROUP_SET, SET_SYSTEM, opt, dst, src)
}
pub fn enable(button: u32) -> HdmvCommand {
    system(ENABLE_BUTTON, Imm(button), Op::Nil)
}
pub fn disable(button: u32) -> HdmvCommand {
    system(DISABLE_BUTTON, Imm(button), Op::Nil)
}
pub fn set_page(page: u32) -> HdmvCommand {
    system(SET_BUTTON_PAGE, Imm(0), Imm(0x8000_0000 | page))
}
pub fn set_button(button: u32) -> HdmvCommand {
    system(SET_BUTTON_PAGE, Imm(0x8000_0000 | button), Imm(0))
}
