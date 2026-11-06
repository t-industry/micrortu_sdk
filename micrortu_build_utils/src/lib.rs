use std::num::NonZeroU8;

use schemars::JsonSchema;
use semver::Version;
use serde::{Deserialize, Serialize};
use validator::Validate;
use wasm_global_shared_data::{NativeBindingDefinition, REQUIRED};

#[derive(Serialize, JsonSchema, Deserialize, Debug)]
pub struct WasmMetadata {
    pub minimum_firmware_version: (u8, u8, u8),
    pub sdk_version: (u8, u8, u8),
    pub blocks: Vec<Block>,
}

#[derive(Serialize, JsonSchema)]
pub struct FirmwareDump {
    pub version: Version,
    pub blocks: Vec<Block>,
}

#[derive(Serialize, JsonSchema, Validate, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Block {
    #[validate(length(min = 1, max = 32))]
    pub name: String,
    pub description: String,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub semver_requirement: Option<String>,
    pub ports: Vec<Port>,
    pub params: Vec<Port>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_conf: Option<BlockConf>,
}

#[derive(Serialize, JsonSchema, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    In,
    Out,
    InOut,
}

#[derive(Serialize, JsonSchema, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[serde(rename_all = "lowercase")]
pub enum IEType {
    TI1 = 1,
    TI3 = 3,
    TI11 = 11,
    TI13 = 13,
    TI15 = 15,
    TI45 = 45,
    TI46 = 46,
    TI49 = 49,
    TI50 = 50,
    TI111 = 111,
    TI112 = 112,
    TI136 = 136,
    TI137 = 137,
    TI138 = 138,
    TI139 = 139,
    TI200 = 200,
    TI201 = 201,
    TI202 = 202,
    TI203 = 203,
}

#[derive(Serialize, JsonSchema, Validate, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Port {
    #[validate(length(min = 1, max = 32))]
    pub name: String,
    #[serde(rename = "type")]
    pub typ: IEType,
    pub description: String,
    pub direction: Direction,
    pub required: bool,
    pub min: NonZeroU8,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<NonZeroU8>,
}

impl TryFrom<u8> for IEType {
    type Error = ConvertError;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::TI1),
            3 => Ok(Self::TI3),
            11 => Ok(Self::TI11),
            13 => Ok(Self::TI13),
            15 => Ok(Self::TI15),
            45 => Ok(Self::TI45),
            46 => Ok(Self::TI46),
            49 => Ok(Self::TI49),
            50 => Ok(Self::TI50),
            111 => Ok(Self::TI111),
            112 => Ok(Self::TI112),
            136 => Ok(Self::TI136),
            137 => Ok(Self::TI137),
            138 => Ok(Self::TI138),
            139 => Ok(Self::TI139),
            200 => Ok(Self::TI200),
            201 => Ok(Self::TI201),
            202 => Ok(Self::TI202),
            203 => Ok(Self::TI203),
            _ => Err(ConvertError),
        }
    }
}

#[derive(Debug)]
pub struct ConvertError;

impl TryFrom<NativeBindingDefinition<'static>> for Port {
    type Error = ConvertError;
    fn try_from(value: NativeBindingDefinition) -> Result<Self, Self::Error> {
        Ok(Self {
            name: value.name.to_string(),
            typ: value.typ.try_into()?,
            description: String::new(),
            direction: match value.direction.0 {
                0 => Direction::In,
                1 => Direction::Out,
                2 => Direction::InOut,
                _ => return Err(ConvertError),
            },
            required: value.flags & REQUIRED != 0,
            min: value.min_size.try_into().map_err(|_| ConvertError)?,
            max: value.max_size,
        })
    }
}

#[derive(Serialize, JsonSchema, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AllowedType {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
}

fn default_required() -> bool {
    true
}

#[derive(Serialize, JsonSchema, Validate, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BlockConf {
    #[serde(default = "default_required")]
    pub required: bool,
    pub fields: Vec<(String, AllowedType)>,
}
