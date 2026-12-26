//! SET commands: arithmetic and bit operations on registers.

use bdj_disc::bdmv::HdmvCommand;

use super::{insn, Flow, HdmvTrace, HdmvVm};

impl HdmvVm {
    pub(super) fn exec_set(&mut self, cmd: &HdmvCommand, dst0: u32, src0: u32) -> Flow {
        if cmd.operand_count < 2 {
            self.complain("missing operand in a SET command");
        }
        let (mut dst, mut src) = (dst0, src0);
        let bit = 1u32.checked_shl(src).unwrap_or(0);
        match cmd.set {
            insn::MOVE => dst = src,
            insn::SWAP => std::mem::swap(&mut dst, &mut src),
            insn::ADD => dst = dst.saturating_add(src),
            insn::SUB => dst = dst.saturating_sub(src),
            insn::MUL => dst = dst.saturating_mul(src),
            insn::DIV => dst = dst.checked_div(src).unwrap_or(u32::MAX),
            insn::MOD => dst = dst.checked_rem(src).unwrap_or(u32::MAX),
            insn::RND => dst = self.random(src),
            insn::AND => dst &= src,
            insn::OR => dst |= src,
            insn::XOR => dst ^= src,
            insn::BITSET => dst |= bit,
            insn::BITCLR => dst &= !bit,
            insn::SHL => dst = dst.checked_shl(src).unwrap_or(0),
            insn::SHR => dst = dst.checked_shr(src).unwrap_or(0),
            other => return self.reject(cmd, other),
        }

        let dst_change = (dst != dst0).then_some((dst0, dst));
        let src_change = (src != src0).then_some((src0, src));
        if dst_change.is_none() && src_change.is_none() {
            return Flow::Next;
        }
        self.record_trace(HdmvTrace::OperandChanged { dst: dst_change, src: src_change });
        for (changed, immediate, reg, value) in [
            (dst_change.is_some(), cmd.dst_is_value, cmd.dst, dst),
            (src_change.is_some(), cmd.src_is_value, cmd.src, src),
        ] {
            if changed && immediate {
                self.complain("store to an immediate operand");
                break;
            } else if changed {
                self.store(reg, value);
            }
        }
        Flow::Next
    }

    /// A value in `1..=range`, from the generator libbluray uses.
    fn random(&mut self, range: u32) -> u32 {
        self.rand = self.rand.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        if range == 0 {
            self.complain("RND with an invalid range (0)");
            return 1;
        }
        (self.rand >> 32) as u32 % range + 1
    }
}
