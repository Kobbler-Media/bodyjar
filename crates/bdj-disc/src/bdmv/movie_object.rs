//! `MovieObject.bdmv`: the programs of HDMV titles.

use crate::error::Result;
use crate::record::Record;

/// One 12-byte HDMV command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdmvCommand {
    pub operand_count: u8,
    pub group: u8,
    pub subgroup: u8,
    pub dst_is_value: bool,
    pub src_is_value: bool,
    pub branch: u8,
    pub compare: u8,
    pub set: u8,
    /// First operand: a register, or a value when `dst_is_value` is set.
    pub dst: u32,
    /// Second operand: a register, or a value when `src_is_value` is set.
    pub src: u32,
}

/// One movie object: a program of HDMV commands.
#[derive(Debug, Clone)]
pub struct MovieObject {
    pub resume_intention_flag: bool,
    /// Whether the user may not call the menu.
    pub menu_call_mask: bool,
    /// Whether the user may not search for titles.
    pub title_search_mask: bool,
    pub commands: Vec<HdmvCommand>,
}

#[derive(Debug, Clone)]
pub struct MovieObjectFile {
    /// BDMV version as four ASCII digits: `0x30323030` is version 2.
    pub version: u32,
    /// Byte offset of the extension data, 0 if absent.
    pub extension_data_start: u32,
    pub objects: Vec<MovieObject>,
}
impl MovieObjectFile {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (file, version) = Record::open(data, b"MOBJ")?;
        let table = file.block(40)?;
        let count = table.u16(4)?;
        let mut rest = table.from(6)?;
        let objects = (0..count).map(|_| MovieObject::take(&mut rest)).collect::<Result<_>>()?;
        Ok(Self { version, extension_data_start: file.u32(8)?, objects })
    }
}

impl MovieObject {
    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let head = rest.take(4)?;
        let flags = head.u8(0)?;
        let commands = rest.entries::<12>(head.u16(2)?.into())?;
        Ok(Self {
            resume_intention_flag: flags & 0x80 != 0,
            menu_call_mask: flags & 0x40 != 0,
            title_search_mask: flags & 0x20 != 0,
            commands: commands.iter().map(HdmvCommand::parse).collect(),
        })
    }
}

impl HdmvCommand {
    /// Decodes one command, from a movie object or a button of an interactive graphics stream.
    pub fn parse(data: &[u8; 12]) -> Self {
        let [op, flags, compare, set, operands @ ..] = *data;
        let operands = u64::from_be_bytes(operands);
        Self {
            operand_count: op >> 5,
            group: op >> 3 & 3,
            subgroup: op & 7,
            dst_is_value: flags & 0x80 != 0,
            src_is_value: flags & 0x40 != 0,
            branch: flags & 0xf,
            compare: compare & 0xf,
            set: set & 0x1f,
            dst: (operands >> 32) as u32,
            src: operands as u32,
        }
    }
}
