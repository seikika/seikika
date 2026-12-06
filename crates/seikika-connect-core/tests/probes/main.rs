//! Probes: connectors Seikika does not ship, acted out against the hub, so the protocol is
//! shown to carry them without Seikika maintaining them (decision D01M939Q54YMW25S35NCQ97VXP5).
//! Each module stands for one kind of connector and plays the messages it would send.

mod actions;
mod airbyte;
mod compat;
mod harness;
mod http;
mod mcp;
mod postgres;
mod singer;
