//! The edge node's opt-in listing register (ADR 0220 decision 3, owner
//! decision 33.111): the register a deployed node is handed before its first
//! pass, wired into `main.rs` under `QIP_LISTING_REGISTER_PATH`.
//!
//! ADR 0220 fixes the shape: a JSON file of `PermissionEntry`-shaped rows
//! and a jurisdiction; unset means no register (the fail-closed default the
//! gateway has always had); a file that cannot be read, does not parse,
//! names an unknown action or authority, records a permission with no
//! reference, or a row whose jurisdiction is not the file's stops the process
//! at start-up naming the reason, and is never lowered to an empty register.
//!
//! The rows are recorded into `CreationPermissions` and handed to the
//! simulated gateway through `permit_listings` before the venue is seeded
//! (R12-MESH-1166). The register is data, not a permission to invent: every
//! reference in the committed register cites a committed SIMULATED / paper
//! record by repository path and SHA-256 (decision 33.111).

use crate::gateway::SimulatedGateway;
use qip_core::error::{Error, Result};
use qip_execution_engine::creation::{
    CreationAction, CreationAuthority, CreationPermissions, CreationRequest,
};
use serde::Deserialize;
use std::path::Path;

/// The variable naming the listing register file. Unset or blank is a node
/// with no register, which is the fail-closed default (ADR 0220 d1).
pub const LISTING_REGISTER_VARIABLE: &str = "QIP_LISTING_REGISTER_PATH";

/// The largest register this node reads, in bytes. A register is a small
/// list of permissions; one larger than this is refused whole rather than
/// read in part.
pub const MAX_REGISTER_BYTES: usize = 64 * 1024;

/// One recorded permission, as the register file states it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PermissionRow {
    authority: String,
    action: String,
    venue: String,
    product: String,
    jurisdiction: String,
    reference: String,
}

/// The register file: the jurisdiction its rows must name and the rows.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterDocument {
    jurisdiction: String,
    permissions: Vec<PermissionRow>,
}

/// The parsed register, ready to hand to a gateway.
#[derive(Clone, Debug)]
pub struct ListingRegister {
    jurisdiction: String,
    permissions: CreationPermissions,
    rows: usize,
}

impl ListingRegister {
    /// Read a register from a file, naming the file in every refusal.
    pub fn read_file(path: &Path) -> Result<Self> {
        let length = std::fs::metadata(path)
            .map_err(|error| {
                Error::invalid(format!(
                    "configuration: {LISTING_REGISTER_VARIABLE} names {}, which cannot be read \
                     ({error}); the node was told to list under that register and will not \
                     start with an empty one. Mount the file, or unset \
                     {LISTING_REGISTER_VARIABLE} to keep the fail-closed default",
                    path.display()
                ))
            })?
            .len();
        if length > MAX_REGISTER_BYTES as u64 {
            return Err(Error::invalid(format!(
                "configuration: the listing register at {} is {length} bytes and this node \
                 reads at most {MAX_REGISTER_BYTES}; it is refused whole rather than read in \
                 part",
                path.display()
            )));
        }
        let text = std::fs::read_to_string(path).map_err(|error| {
            Error::invalid(format!(
                "configuration: the listing register at {} cannot be read: {error}",
                path.display()
            ))
        })?;
        Self::from_json(&text, &path.display().to_string())
    }

    /// Parse and validate a register's text against the path it came from.
    pub fn from_json(text: &str, path: &str) -> Result<Self> {
        let document: RegisterDocument = serde_json::from_str(text).map_err(|error| {
            Error::invalid(format!(
                "configuration: the listing register at {path} does not parse: {error}"
            ))
        })?;
        if document.jurisdiction.trim().is_empty() {
            return Err(Error::invalid(format!(
                "configuration: the listing register at {path} names no jurisdiction; a \
                 permission with no jurisdiction cannot match any request"
            )));
        }
        if document.permissions.is_empty() {
            return Err(Error::invalid(format!(
                "configuration: the listing register at {path} records no permission; a \
                 register that admits nothing is refused rather than read as an empty one"
            )));
        }
        let mut permissions = CreationPermissions::new();
        for (index, row) in document.permissions.iter().enumerate() {
            let authority = match row.authority.as_str() {
                "venue" => CreationAuthority::Venue,
                "product" => CreationAuthority::Product,
                "jurisdiction" => CreationAuthority::Jurisdiction,
                other => {
                    return Err(Error::invalid(format!(
                        "configuration: the listing register at {path} row {index} names \
                         authority `{other}`; the authorities are venue, product and \
                         jurisdiction"
                    )));
                }
            };
            let action = match row.action.as_str() {
                "create" => CreationAction::Create,
                "list" => CreationAction::List,
                "seed" => CreationAction::Seed,
                other => {
                    return Err(Error::invalid(format!(
                        "configuration: the listing register at {path} row {index} names action \
                         `{other}`; the actions are create, list and seed"
                    )));
                }
            };
            if row.jurisdiction != document.jurisdiction {
                return Err(Error::invalid(format!(
                    "configuration: the listing register at {path} row {index} is in \
                     jurisdiction `{}` and the register's jurisdiction is `{}`; a row recorded \
                     under another jurisdiction would bind nothing",
                    row.jurisdiction, document.jurisdiction
                )));
            }
            if row.reference.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "configuration: the listing register at {path} row {index} records a \
                     permission with no reference; cite the committed SIMULATED / paper record \
                     it rests on"
                )));
            }
            let request = CreationRequest::new(
                action,
                row.venue.as_str(),
                row.product.as_str(),
                row.jurisdiction.as_str(),
            );
            permissions
                .record(authority, &request, row.reference.trim())
                .map_err(|error| {
                    Error::invalid(format!(
                        "configuration: the listing register at {path} row {index}: {}",
                        error.message()
                    ))
                })?;
        }
        Ok(Self {
            jurisdiction: document.jurisdiction.trim().to_string(),
            permissions,
            rows: document.permissions.len(),
        })
    }

    /// How many permission rows the register records.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The jurisdiction every row is recorded in.
    pub fn jurisdiction(&self) -> &str {
        &self.jurisdiction
    }

    /// Hand the register to the gateway, replacing any it held.
    pub fn apply(&self, gateway: &mut SimulatedGateway) -> Result<()> {
        gateway
            .permit_listings(self.permissions.clone(), &self.jurisdiction)
            .map_err(|error| {
                Error::invalid(format!(
                    "configuration: {LISTING_REGISTER_VARIABLE}: {}",
                    error.message()
                ))
            })
    }
}
