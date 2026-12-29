//! Runs one tempo simulation over several processes or hosts. See [`tempo_runtime::cluster`] for how a runtime
//! splits its actors over nodes; this crate supplies the [`Link`](tempo_runtime::Link) between them:
//!
//! - [`StrictLink`]: the exact cross-node window protocol (results identical to a single process);
//! - [`steer`]: how to slow the clock the nodes of a best-effort run follow when one of them can't keep up;
//! - transports: [`MemoryNetwork`] (several nodes in one process, for tests) and [`TcpTransport`];
//! - [`field_codec`]: how field updates cross nodes.

mod link;
mod pace;
mod transport;
mod wire;

pub use link::{AppHandler, Arrivals, LinkStats, StrictLink};
pub use pace::{PACE_EVERY, Steer, steer};
pub use transport::{FrameSink, MemoryNetwork, TcpTransport, Transport};
pub use wire::{FieldCodec, field_codec};
