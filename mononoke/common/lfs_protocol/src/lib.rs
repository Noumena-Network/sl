/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

mod protocol;
mod str_serialized;

pub use protocol::ObjectAction;
pub use protocol::ObjectError;
pub use protocol::ObjectStatus;
pub use protocol::Operation;
pub use protocol::RequestBatch;
pub use protocol::RequestObject;
pub use protocol::ResponseBatch;
pub use protocol::ResponseError;
pub use protocol::ResponseObject;
pub use protocol::Sha256;
pub use protocol::Transfer;
pub use protocol::git_lfs_mime;

pub fn request_batch_to_json(batch: &RequestBatch) -> serde_json::Result<String> {
    serde_json::to_string(batch)
}

pub fn response_batch_from_slice(bytes: &[u8]) -> serde_json::Result<ResponseBatch> {
    serde_json::from_slice(bytes)
}

pub fn response_batch_to_json(batch: &ResponseBatch) -> serde_json::Result<String> {
    serde_json::to_string(batch)
}
