/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;
pub use platform::LocalFontIdentifier;
#[cfg(target_os = "windows")]
pub use platform::create_face;
use serde::{Deserialize, Serialize};
use servo_url::ServoUrl;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Eq, Hash, MallocSizeOf, PartialEq, Serialize)]
pub enum FontIdentifier {
    Local(LocalFontIdentifier),
    Web(ServoUrl),
    ArrayBuffer(Uuid),
}

impl FontIdentifier {
    pub fn index(&self) -> u32 {
        match *self {
            Self::Local(ref local_font_identifier) => local_font_identifier.index(),
            Self::Web(_) | Self::ArrayBuffer(_) => 0,
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
mod platform {
    use std::fs::File;
    use std::path::{Path, PathBuf};

    use malloc_size_of_derive::MallocSizeOf;
    use memmap2::Mmap;
    use serde::{Deserialize, Serialize};
    use style::Atom;
    use webrender_api::NativeFontHandle;

    use crate::{FontData, FontDataAndIndex};

    /// An identifier for a local font on systems using Freetype.
    #[derive(Clone, Debug, Deserialize, Eq, Hash, MallocSizeOf, PartialEq, Serialize)]
    pub struct LocalFontIdentifier {
        /// The path to the font.
        pub path: Atom,
        /// The variation index within the font.
        pub face_index: u16,
        /// The index of the named instance within the font.
        ///
        /// For non-variable fonts, this is ignored.
        pub named_instance_index: u16,
    }

    impl LocalFontIdentifier {
        pub fn index(&self) -> u32 {
            self.face_index as u32
        }

        pub fn named_instance_index(&self) -> u32 {
            self.named_instance_index as u32
        }

        /// The handle by which WebRender loads the font from its file, or `None` if the file
        /// cannot be opened any more, for example because the font was uninstalled.
        pub fn native_font_handle(&self) -> Option<NativeFontHandle> {
            File::open(Path::new(&*self.path)).ok()?;
            Some(NativeFontHandle {
                path: PathBuf::from(&*self.path),
                index: self.face_index as u32,
            })
        }

        #[expect(unsafe_code)]
        pub fn font_data_and_index(&self) -> Option<FontDataAndIndex> {
            let file = File::open(Path::new(&*self.path)).ok()?;
            let mmap = unsafe { Mmap::map(&file).ok()? };

            Some(FontDataAndIndex {
                data: FontData::from_mmap(mmap),
                index: self.face_index as u32,
            })
        }

        /// Fontconfig and FreeType use a packed format to represent face and
        /// named instance indexes in a single integer. The first 16 bits make
        /// up the named instance index and the second 16 bits make up the
        /// face index.
        ///
        /// See <https://freetype.org/freetype2/docs/reference/ft2-face_creation.html#ft_open_face>
        /// for more information.
        pub fn face_index_for_freetype(&self) -> u32 {
            ((self.named_instance_index()) << 16) | self.index()
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::fs::File;
    use std::path::Path;

    use log::warn;
    use malloc_size_of_derive::MallocSizeOf;
    use memmap2::Mmap;
    use read_fonts::types::NameId;
    use read_fonts::{FileRef, TableProvider};
    use serde::{Deserialize, Serialize};
    use style::Atom;
    use webrender_api::NativeFontHandle;

    use crate::{FontData, FontDataAndIndex};

    /// An identifier for a local font on a MacOS system. These values comes from the CoreText
    /// CTFontCollection. Note that `path` here is required. We do not load fonts that do not
    /// have paths.
    #[derive(Clone, Debug, Deserialize, Eq, Hash, MallocSizeOf, PartialEq, Serialize)]
    pub struct LocalFontIdentifier {
        pub postscript_name: Atom,
        pub path: Atom,
    }

    impl LocalFontIdentifier {
        /// The handle by which WebRender loads the font, or `None` if its file cannot be
        /// opened any more.
        pub fn native_font_handle(&self) -> Option<NativeFontHandle> {
            File::open(Path::new(&*self.path)).ok()?;
            Some(NativeFontHandle {
                name: self.postscript_name.to_string(),
                path: self.path.to_string(),
            })
        }

        pub(crate) fn index(&self) -> u32 {
            0
        }

        #[expect(unsafe_code)]
        pub fn font_data_and_index(&self) -> Option<FontDataAndIndex> {
            let file = File::open(Path::new(&*self.path)).ok()?;
            let mmap = unsafe { Mmap::map(&file).ok()? };

            // Determine index
            let file_ref = FileRef::new(mmap.as_ref()).ok()?;
            let index = ttc_index_from_postscript_name(file_ref, &self.postscript_name);

            Some(FontDataAndIndex {
                data: FontData::from_mmap(mmap),
                index,
            })
        }
    }

    /// CoreText font enumeration gives us a Postscript name rather than an index.
    /// This functions maps from a Postscript name to an index.
    ///
    /// This mapping works for single-font files and for simple TTC files, but may not work in all cases.
    /// We are not 100% sure which cases (if any) will not work. But we suspect that variable fonts may cause
    /// issues due to the Postscript names corresponding to instances not being straightforward, and the possibility
    /// that CoreText may return a non-standard in that scenerio.
    fn ttc_index_from_postscript_name(font_file: FileRef<'_>, postscript_name: &str) -> u32 {
        match font_file {
            // File only contains one font: simply return 0
            FileRef::Font(_) => 0,
            // File is a collection: iterate through each font in the collection and check
            // whether the name matches
            FileRef::Collection(collection) => {
                for i in 0..collection.len() {
                    let font = collection.get(i).unwrap();
                    let name_table = font.name().unwrap();
                    if name_table
                        .name_record()
                        .iter()
                        .filter(|record| record.name_id() == NameId::POSTSCRIPT_NAME)
                        .any(|record| {
                            record
                                .string(name_table.string_data())
                                .unwrap()
                                .chars()
                                .eq(postscript_name.chars())
                        })
                    {
                        return i;
                    }
                }

                // If we fail to find a font, just use the first font in the file.
                warn!(
                    "Font with postscript_name {} not found in collection",
                    postscript_name
                );
                0
            },
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::fs::File;
    use std::hash::Hash;
    use std::sync::Arc;

    use dwrote::{Font, FontCollection, FontDescriptor, FontFace, FontFile};
    use malloc_size_of_derive::MallocSizeOf;
    use memmap2::Mmap;
    use serde::{Deserialize, Serialize};
    use webrender_api::NativeFontHandle;
    use winapi::shared::winerror::S_OK;
    use wio::com::ComPtr;

    use crate::{FontData, FontDataAndIndex};

    /// An identifier for a local font on a Windows system.
    #[derive(Clone, Debug, Deserialize, MallocSizeOf, PartialEq, Serialize)]
    pub struct LocalFontIdentifier {
        /// The FontDescriptor of this font.
        #[ignore_malloc_size_of = "dwrote does not support MallocSizeOf"]
        pub font_descriptor: Arc<FontDescriptor>,
        /// The index of the face in its file, which the process that lists the fonts finds out,
        /// so that a content process does not have to ask DirectWrite for the system's fonts.
        pub face_index: u32,
    }

    /// The face of `font`, or `None` where DirectWrite cannot make it, for example because the
    /// font's file is gone or may not be read. `Font::create_font_face` of `dwrote` panics then,
    /// and a panic in the system font service ends all text in the browser.
    #[expect(unsafe_code)]
    pub fn create_face(font: &Font) -> Option<FontFace> {
        let mut face = std::ptr::null_mut();
        // SAFETY: `as_ptr` is the `IDWriteFont` that `font` holds a reference to, and `face` is
        // a place for the one pointer that the call writes.
        let result = unsafe { (*font.as_ptr()).CreateFontFace(&mut face) };
        if result != S_OK {
            return None;
        }
        // SAFETY: after `S_OK`, `face` is a font face with one reference, which `ComPtr` takes.
        Some(FontFace::take(unsafe { ComPtr::from_raw(face) }))
    }

    /// The file of `file` mapped into memory, or `None` if it has no path or cannot be opened.
    #[expect(unsafe_code)]
    fn map_font_file(file: &FontFile) -> Option<Mmap> {
        let file = File::open(file.font_file_path().ok()?).ok()?;
        // SAFETY: the map is read only. A system font's file is not rewritten in place: Windows
        // installs a new version beside it, and DirectWrite maps the same file itself.
        unsafe { Mmap::map(&file).ok() }
    }

    impl LocalFontIdentifier {
        /// The identifier of the system font that `font_descriptor` names, or `None` if its face
        /// cannot be made. This asks DirectWrite for the system's fonts and opens the font's file,
        /// so it is for the process that lists the fonts and not for a content process.
        pub fn new(font_descriptor: FontDescriptor) -> Option<Self> {
            Self::new_in(&FontCollection::system(), font_descriptor, &create_face)
        }

        /// [`Self::new`] for a font of `collection`, made by `make_face`, which is
        /// [`create_face`] outside tests: a test can bring a face that cannot be made.
        pub fn new_in(
            collection: &FontCollection,
            font_descriptor: FontDescriptor,
            make_face: &dyn Fn(&Font) -> Option<FontFace>,
        ) -> Option<Self> {
            // The same way to the face as in `font_data_and_index`, so that the index is that of
            // the file whose bytes are sent.
            let font = collection.font_from_descriptor(&font_descriptor).ok()??;
            let face_index = make_face(&font)?.get_index();
            Some(Self {
                font_descriptor: Arc::new(font_descriptor),
                face_index,
            })
        }

        pub fn index(&self) -> u32 {
            self.face_index
        }

        /// The handle by which WebRender loads the font from its file, or `None` if the face
        /// cannot be made or its file cannot be opened any more, for example because the font
        /// was uninstalled.
        pub fn native_font_handle(&self) -> Option<NativeFontHandle> {
            self.native_font_handle_in(&FontCollection::system(), &create_face)
        }

        /// [`Self::native_font_handle`] with a collection and a maker of faces, as
        /// [`Self::new_in`] has them.
        pub fn native_font_handle_in(
            &self,
            collection: &FontCollection,
            make_face: &dyn Fn(&Font) -> Option<FontFace>,
        ) -> Option<NativeFontHandle> {
            let font = collection
                .font_from_descriptor(&self.font_descriptor)
                .ok()??;
            let face = make_face(&font)?;
            let path = face.files().ok()?.first()?.font_file_path().ok()?;
            // DirectWrite can make the face of a font whose file is gone, so ask the file.
            std::fs::File::open(&path).ok()?;
            Some(NativeFontHandle {
                path,
                index: face.get_index(),
            })
        }

        pub fn font_data_and_index(&self) -> Option<FontDataAndIndex> {
            self.font_data_and_index_in(&FontCollection::system(), &create_face)
        }

        /// [`Self::font_data_and_index`] with a collection and a maker of faces, as
        /// [`Self::new_in`] has them.
        pub fn font_data_and_index_in(
            &self,
            collection: &FontCollection,
            make_face: &dyn Fn(&Font) -> Option<FontFace>,
        ) -> Option<FontDataAndIndex> {
            let font = collection
                .font_from_descriptor(&self.font_descriptor)
                .ok()??;
            let face = make_face(&font)?;
            let index = face.get_index();
            let files = face.files().ok()?;

            // The file is mapped and not read: a font for Chinese, Japanese, Korean or emoji can
            // be 30 MB, and the service keeps what it answers until the browser ends. Bytes that
            // are read would be private memory of this process; the pages of a map are those of
            // the file, which DirectWrite maps too.
            let file = files.first()?;
            let data = match map_font_file(file) {
                Some(map) => FontData::from_mmap(map),
                // A font that is not a file on a local disk has no path to map.
                None => FontData::from_bytes(&file.font_file_bytes().ok()?),
            };

            Some(FontDataAndIndex { data, index })
        }
    }

    impl Eq for LocalFontIdentifier {}

    impl Hash for LocalFontIdentifier {
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            self.font_descriptor.family_name.hash(state);
            self.font_descriptor.weight.to_u32().hash(state);
            self.font_descriptor.stretch.to_u32().hash(state);
            self.font_descriptor.style.to_u32().hash(state);
        }
    }
}
