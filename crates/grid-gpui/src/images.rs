// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Images for image cells, loaded by the host: the grid asks for the
//! address of each image a visible cell needs, once, and keeps what
//! the host hands back by address, within a byte budget, dropping the
//! least recently drawn first. The grid itself reads no file and
//! opens no connection.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use ui::{Context, RenderImage};

use crate::state::GridState;

/// The bytes of decoded images the grid keeps unless the host says
/// otherwise: 64 MiB.
pub const IMAGE_CACHE_BYTES: usize = 64 << 20;

/// Starts loading an image by its address. The grid calls it while it
/// lays out a frame, so it must not update the grid itself: it starts
/// the load and later hands the result to [`GridState::set_image`].
pub type ImageLoader = Rc<dyn Fn(&str)>;

/// Where an image a cell wants stands.
#[derive(Clone)]
pub enum ImageState {
    /// Asked for and not in yet: the cell paints a placeholder.
    Loading,
    /// Loaded.
    Ready(Arc<RenderImage>),
    /// It could not be loaded: the cell paints a broken image.
    Failed,
}

impl fmt::Debug for ImageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Loading => "Loading",
            Self::Ready(_) => "Ready",
            Self::Failed => "Failed",
        })
    }
}

impl PartialEq for ImageState {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Ready(a), Self::Ready(b)) => Arc::ptr_eq(a, b),
            (Self::Loading, Self::Loading) | (Self::Failed, Self::Failed) => true,
            _ => false,
        }
    }
}

struct Entry {
    state: ImageState,
    bytes: usize,
    used: u64,
}

/// The images the grid holds, by address.
pub(crate) struct Images {
    entries: HashMap<Arc<str>, Entry>,
    loader: Option<ImageLoader>,
    budget: usize,
    held: usize,
    clock: u64,
    asked: u64,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            loader: None,
            budget: IMAGE_CACHE_BYTES,
            held: 0,
            clock: 0,
            asked: 0,
        }
    }
}

fn bytes_of(image: &RenderImage) -> usize {
    let size = image.size(0);
    let pixels = (size.width.0.max(0) as usize).saturating_mul(size.height.0.max(0) as usize);
    pixels.saturating_mul(4).max(1)
}

impl Images {
    /// The image at an address as a cell draws it now; asks the loader
    /// once for one not held. `None` with no loader set.
    pub(crate) fn wanted(&mut self, address: &str) -> Option<ImageState> {
        self.clock += 1;
        if let Some(entry) = self.entries.get_mut(address) {
            entry.used = self.clock;
            return Some(entry.state.clone());
        }
        let loader = self.loader.clone()?;
        let entry = Entry { state: ImageState::Loading, bytes: 0, used: self.clock };
        self.entries.insert(Arc::from(address), entry);
        self.asked += 1;
        loader(address);
        Some(ImageState::Loading)
    }

    fn put(&mut self, address: &str, state: ImageState) {
        let bytes = match &state {
            ImageState::Ready(image) => bytes_of(image),
            _ => 0,
        };
        self.clock += 1;
        let entry = Entry { state, bytes, used: self.clock };
        if let Some(old) = self.entries.insert(Arc::from(address), entry) {
            self.held -= old.bytes;
        }
        self.held += bytes;
        self.trim();
    }

    /// Drops the least recently drawn images until what is held fits
    /// the budget; an image asked for and not in yet stays.
    fn trim(&mut self) {
        while self.held > self.budget {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, entry)| entry.bytes > 0)
                .min_by_key(|(_, entry)| entry.used)
                .map(|(address, _)| address.clone());
            let Some(address) = oldest else { break };
            if let Some(entry) = self.entries.remove(&address) {
                self.held -= entry.bytes;
            }
        }
    }
}

impl GridState {
    /// Sets what loads images for image cells; `None` loads none, and
    /// image cells show their placeholder. The grid calls the loader
    /// once for each address a visible cell needs and does not hold,
    /// never for a cell out of view.
    pub fn set_image_loader(&mut self, loader: Option<ImageLoader>, cx: &mut Context<Self>) {
        self.images.loader = loader;
        cx.notify();
    }

    /// Hands the grid the image loaded for an address, or that it
    /// failed ([`ImageState::Failed`]). Images past the byte budget
    /// drop the least recently drawn first, to be asked for again when
    /// drawn again.
    pub fn set_image(&mut self, address: &str, image: ImageState, cx: &mut Context<Self>) {
        self.images.put(address, image);
        cx.notify();
    }

    /// Sets how many bytes of decoded images the grid keeps
    /// ([`IMAGE_CACHE_BYTES`] unless set).
    pub fn set_image_budget(&mut self, bytes: usize, cx: &mut Context<Self>) {
        self.images.budget = bytes;
        self.images.trim();
        cx.notify();
    }

    /// How many bytes of decoded images the grid holds now.
    pub fn image_bytes(&self) -> usize {
        self.images.held
    }

    /// How many times the grid has asked its loader for an image.
    pub fn images_asked(&self) -> u64 {
        self.images.asked
    }

    /// Where the image at an address stands for the grid, if it was
    /// asked for or handed over and is still held.
    pub fn image_state(&self, address: &str) -> Option<ImageState> {
        self.images.entries.get(address).map(|entry| entry.state.clone())
    }

    pub(crate) fn image_for(&mut self, address: &str) -> Option<ImageState> {
        self.images.wanted(address)
    }
}
