//! Game image identities. A disk update while the game is running must never
//! select a layout for a different loaded image.
pub const STEAM_27313933: u32 = 27_313_933;
pub const STEAM_27408575: u32 = 27_408_575;
pub const STEAM_27501645: u32 = 27_501_645;
pub const STEAM_27594712: u32 = 27_594_712;

struct Image {
    build: u32,
    codeview_rva: u32,
    codeview: &'static [u8; 24],
    sha256: &'static str,
}

const IMAGES: &[Image] = &[
    Image {
        build: STEAM_27501645,
        codeview_rva: 0xd0f280,
        codeview: b"RSDS\xf1\x04\xac\x61\xdb\xcc\x92\x41\x85\x02\x1c\x33\x3f\xe5\xf8\x52\x02\0\0\0",
        sha256: "af5eafa87792014b844353b2b3ed1e36ed9f5efa673ccdfbe6d05502b9aa02cc",
    },
    Image {
        // Steam updated the executable after the original write profile was
        // verified. Keep this image readable while its write locations are
        // being re-validated independently.
        build: STEAM_27594712,
        codeview_rva: 0xd1030c,
        codeview: b"RSDS\x8a\xb3\xda\xf4\xde\x5b\x44\x49\x90\x2e\x0c\xba\xd8\x3b\xe2\xad\x01\0\0\0",
        sha256: "181a0d01d2b9bbf1196554a3d57c99d1f21c786aa0664fb75fa4c5a2c8fa9d95",
    },
    Image {
        build: STEAM_27408575,
        codeview_rva: 0xcfe73c,
        codeview: b"RSDS\xfe\xcf\xcc\x5d\xf6\x27\xc5\x42\x9b\x6b\x8a\x0d\xc0\xa4\x83\x9f\x02\0\0\0",
        sha256: "c1b833bfafbe8cb1d910fbc5de746e439e11de9eb7301e698e9348867fb79fb8",
    },
    Image {
        build: STEAM_27313933,
        codeview_rva: 0xcfe7b0,
        codeview: b"RSDS\xe6\xbf\xe3\xe7\x36\xbb\x8b\x49\x99\x67\xb2\xfa\xce\xaa\x1a\x41\x02\0\0\0",
        sha256: "f6b406a698af6c00aac1bee742fa74addb8abff95d6a0de600076e4b827dfa09",
    },
];

pub fn supports_steam_read(build: Option<u32>) -> bool {
    IMAGES.iter().any(|i| Some(i.build) == build)
}

/// Whether the live memory write protocol is confirmed for the loaded image.
///
/// Steam 27594712 uses the current layout profile and its generic field writes
/// are checked by read-back in the feature transaction. Older images remain
/// readable until their write locations are rechecked.
pub fn supports_steam_write(build: Option<u32>) -> bool {
    matches!(build, Some(STEAM_27501645) | Some(STEAM_27594712))
}

pub fn matches_steam_read_build(build: Option<u32>, digest: &str) -> bool {
    IMAGES
        .iter()
        .any(|i| Some(i.build) == build && i.sha256.eq_ignore_ascii_case(digest))
}

#[cfg(any(windows, test))]
pub(crate) fn loaded_build(mut read: impl FnMut(u32) -> Option<[u8; 24]>) -> Option<u32> {
    IMAGES
        .iter()
        .find(|i| read(i.codeview_rva).as_ref() == Some(i.codeview))
        .map(|i| i.build)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_images_require_matching_location_guid_age_and_file_digest() {
        for image in IMAGES {
            let id = Some(image.build);
            assert!(supports_steam_read(id));
            assert_eq!(
                loaded_build(|r| (r == image.codeview_rva).then_some(*image.codeview)),
                id
            );
            for i in [0, 4, 19, 20, 23] {
                let mut damaged = *image.codeview;
                damaged[i] ^= 1;
                assert_eq!(loaded_build(|_| Some(damaged)), None);
            }
            for other in IMAGES {
                assert_eq!(
                    matches_steam_read_build(id, other.sha256),
                    image.build == other.build
                );
                assert_eq!(
                    loaded_build(|r| (r == other.codeview_rva).then_some(*image.codeview)) == id,
                    image.build == other.build
                );
            }
        }
        assert!(!supports_steam_read(None));
        assert!(!supports_steam_read(Some(STEAM_27408575 + 1)));
        assert!(supports_steam_read(Some(STEAM_27501645)));
        assert!(supports_steam_write(Some(STEAM_27501645)));
        assert!(supports_steam_write(Some(STEAM_27594712)));
        assert!(!supports_steam_write(Some(STEAM_27408575)));
        assert!(!supports_steam_write(Some(STEAM_27313933)));
        assert!(!supports_steam_write(None));
        assert_eq!(loaded_build(|_| None), None);
    }
}
