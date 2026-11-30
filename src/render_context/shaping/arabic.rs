//! The Arabic presentation forms of Arabic letters and the lam-alef
//! ligatures, from the `<isolated>`, `<initial>`, `<medial>` and `<final>`
//! decompositions of the characters in the Arabic Presentation Forms-A and
//! Presentation Forms-B blocks of Unicode 18.0's `UnicodeData.txt`.

/// The presentation forms of each Arabic letter that has any, sorted by
/// letter: its isolated, initial, medial and final forms.
pub(super) const FORMS: &[(char, [Option<char>; 4])] = &[
    ('\u{0621}', [Some('\u{FE80}'), None, None, None]),
    ('\u{0622}', [Some('\u{FE81}'), None, None, Some('\u{FE82}')]),
    ('\u{0623}', [Some('\u{FE83}'), None, None, Some('\u{FE84}')]),
    ('\u{0624}', [Some('\u{FE85}'), None, None, Some('\u{FE86}')]),
    ('\u{0625}', [Some('\u{FE87}'), None, None, Some('\u{FE88}')]),
    (
        '\u{0626}',
        [
            Some('\u{FE89}'),
            Some('\u{FE8B}'),
            Some('\u{FE8C}'),
            Some('\u{FE8A}'),
        ],
    ),
    ('\u{0627}', [Some('\u{FE8D}'), None, None, Some('\u{FE8E}')]),
    (
        '\u{0628}',
        [
            Some('\u{FE8F}'),
            Some('\u{FE91}'),
            Some('\u{FE92}'),
            Some('\u{FE90}'),
        ],
    ),
    ('\u{0629}', [Some('\u{FE93}'), None, None, Some('\u{FE94}')]),
    (
        '\u{062A}',
        [
            Some('\u{FE95}'),
            Some('\u{FE97}'),
            Some('\u{FE98}'),
            Some('\u{FE96}'),
        ],
    ),
    (
        '\u{062B}',
        [
            Some('\u{FE99}'),
            Some('\u{FE9B}'),
            Some('\u{FE9C}'),
            Some('\u{FE9A}'),
        ],
    ),
    (
        '\u{062C}',
        [
            Some('\u{FE9D}'),
            Some('\u{FE9F}'),
            Some('\u{FEA0}'),
            Some('\u{FE9E}'),
        ],
    ),
    (
        '\u{062D}',
        [
            Some('\u{FEA1}'),
            Some('\u{FEA3}'),
            Some('\u{FEA4}'),
            Some('\u{FEA2}'),
        ],
    ),
    (
        '\u{062E}',
        [
            Some('\u{FEA5}'),
            Some('\u{FEA7}'),
            Some('\u{FEA8}'),
            Some('\u{FEA6}'),
        ],
    ),
    ('\u{062F}', [Some('\u{FEA9}'), None, None, Some('\u{FEAA}')]),
    ('\u{0630}', [Some('\u{FEAB}'), None, None, Some('\u{FEAC}')]),
    ('\u{0631}', [Some('\u{FEAD}'), None, None, Some('\u{FEAE}')]),
    ('\u{0632}', [Some('\u{FEAF}'), None, None, Some('\u{FEB0}')]),
    (
        '\u{0633}',
        [
            Some('\u{FEB1}'),
            Some('\u{FEB3}'),
            Some('\u{FEB4}'),
            Some('\u{FEB2}'),
        ],
    ),
    (
        '\u{0634}',
        [
            Some('\u{FEB5}'),
            Some('\u{FEB7}'),
            Some('\u{FEB8}'),
            Some('\u{FEB6}'),
        ],
    ),
    (
        '\u{0635}',
        [
            Some('\u{FEB9}'),
            Some('\u{FEBB}'),
            Some('\u{FEBC}'),
            Some('\u{FEBA}'),
        ],
    ),
    (
        '\u{0636}',
        [
            Some('\u{FEBD}'),
            Some('\u{FEBF}'),
            Some('\u{FEC0}'),
            Some('\u{FEBE}'),
        ],
    ),
    (
        '\u{0637}',
        [
            Some('\u{FEC1}'),
            Some('\u{FEC3}'),
            Some('\u{FEC4}'),
            Some('\u{FEC2}'),
        ],
    ),
    (
        '\u{0638}',
        [
            Some('\u{FEC5}'),
            Some('\u{FEC7}'),
            Some('\u{FEC8}'),
            Some('\u{FEC6}'),
        ],
    ),
    (
        '\u{0639}',
        [
            Some('\u{FEC9}'),
            Some('\u{FECB}'),
            Some('\u{FECC}'),
            Some('\u{FECA}'),
        ],
    ),
    (
        '\u{063A}',
        [
            Some('\u{FECD}'),
            Some('\u{FECF}'),
            Some('\u{FED0}'),
            Some('\u{FECE}'),
        ],
    ),
    (
        '\u{0641}',
        [
            Some('\u{FED1}'),
            Some('\u{FED3}'),
            Some('\u{FED4}'),
            Some('\u{FED2}'),
        ],
    ),
    (
        '\u{0642}',
        [
            Some('\u{FED5}'),
            Some('\u{FED7}'),
            Some('\u{FED8}'),
            Some('\u{FED6}'),
        ],
    ),
    (
        '\u{0643}',
        [
            Some('\u{FED9}'),
            Some('\u{FEDB}'),
            Some('\u{FEDC}'),
            Some('\u{FEDA}'),
        ],
    ),
    (
        '\u{0644}',
        [
            Some('\u{FEDD}'),
            Some('\u{FEDF}'),
            Some('\u{FEE0}'),
            Some('\u{FEDE}'),
        ],
    ),
    (
        '\u{0645}',
        [
            Some('\u{FEE1}'),
            Some('\u{FEE3}'),
            Some('\u{FEE4}'),
            Some('\u{FEE2}'),
        ],
    ),
    (
        '\u{0646}',
        [
            Some('\u{FEE5}'),
            Some('\u{FEE7}'),
            Some('\u{FEE8}'),
            Some('\u{FEE6}'),
        ],
    ),
    (
        '\u{0647}',
        [
            Some('\u{FEE9}'),
            Some('\u{FEEB}'),
            Some('\u{FEEC}'),
            Some('\u{FEEA}'),
        ],
    ),
    ('\u{0648}', [Some('\u{FEED}'), None, None, Some('\u{FEEE}')]),
    (
        '\u{0649}',
        [
            Some('\u{FEEF}'),
            Some('\u{FBE8}'),
            Some('\u{FBE9}'),
            Some('\u{FEF0}'),
        ],
    ),
    (
        '\u{064A}',
        [
            Some('\u{FEF1}'),
            Some('\u{FEF3}'),
            Some('\u{FEF4}'),
            Some('\u{FEF2}'),
        ],
    ),
    ('\u{0671}', [Some('\u{FB50}'), None, None, Some('\u{FB51}')]),
    ('\u{0677}', [Some('\u{FBDD}'), None, None, None]),
    (
        '\u{0679}',
        [
            Some('\u{FB66}'),
            Some('\u{FB68}'),
            Some('\u{FB69}'),
            Some('\u{FB67}'),
        ],
    ),
    (
        '\u{067A}',
        [
            Some('\u{FB5E}'),
            Some('\u{FB60}'),
            Some('\u{FB61}'),
            Some('\u{FB5F}'),
        ],
    ),
    (
        '\u{067B}',
        [
            Some('\u{FB52}'),
            Some('\u{FB54}'),
            Some('\u{FB55}'),
            Some('\u{FB53}'),
        ],
    ),
    (
        '\u{067E}',
        [
            Some('\u{FB56}'),
            Some('\u{FB58}'),
            Some('\u{FB59}'),
            Some('\u{FB57}'),
        ],
    ),
    (
        '\u{067F}',
        [
            Some('\u{FB62}'),
            Some('\u{FB64}'),
            Some('\u{FB65}'),
            Some('\u{FB63}'),
        ],
    ),
    (
        '\u{0680}',
        [
            Some('\u{FB5A}'),
            Some('\u{FB5C}'),
            Some('\u{FB5D}'),
            Some('\u{FB5B}'),
        ],
    ),
    (
        '\u{0683}',
        [
            Some('\u{FB76}'),
            Some('\u{FB78}'),
            Some('\u{FB79}'),
            Some('\u{FB77}'),
        ],
    ),
    (
        '\u{0684}',
        [
            Some('\u{FB72}'),
            Some('\u{FB74}'),
            Some('\u{FB75}'),
            Some('\u{FB73}'),
        ],
    ),
    (
        '\u{0686}',
        [
            Some('\u{FB7A}'),
            Some('\u{FB7C}'),
            Some('\u{FB7D}'),
            Some('\u{FB7B}'),
        ],
    ),
    (
        '\u{0687}',
        [
            Some('\u{FB7E}'),
            Some('\u{FB80}'),
            Some('\u{FB81}'),
            Some('\u{FB7F}'),
        ],
    ),
    ('\u{0688}', [Some('\u{FB88}'), None, None, Some('\u{FB89}')]),
    ('\u{068C}', [Some('\u{FB84}'), None, None, Some('\u{FB85}')]),
    ('\u{068D}', [Some('\u{FB82}'), None, None, Some('\u{FB83}')]),
    ('\u{068E}', [Some('\u{FB86}'), None, None, Some('\u{FB87}')]),
    ('\u{0691}', [Some('\u{FB8C}'), None, None, Some('\u{FB8D}')]),
    ('\u{0698}', [Some('\u{FB8A}'), None, None, Some('\u{FB8B}')]),
    (
        '\u{06A4}',
        [
            Some('\u{FB6A}'),
            Some('\u{FB6C}'),
            Some('\u{FB6D}'),
            Some('\u{FB6B}'),
        ],
    ),
    (
        '\u{06A6}',
        [
            Some('\u{FB6E}'),
            Some('\u{FB70}'),
            Some('\u{FB71}'),
            Some('\u{FB6F}'),
        ],
    ),
    (
        '\u{06A9}',
        [
            Some('\u{FB8E}'),
            Some('\u{FB90}'),
            Some('\u{FB91}'),
            Some('\u{FB8F}'),
        ],
    ),
    (
        '\u{06AD}',
        [
            Some('\u{FBD3}'),
            Some('\u{FBD5}'),
            Some('\u{FBD6}'),
            Some('\u{FBD4}'),
        ],
    ),
    (
        '\u{06AF}',
        [
            Some('\u{FB92}'),
            Some('\u{FB94}'),
            Some('\u{FB95}'),
            Some('\u{FB93}'),
        ],
    ),
    (
        '\u{06B1}',
        [
            Some('\u{FB9A}'),
            Some('\u{FB9C}'),
            Some('\u{FB9D}'),
            Some('\u{FB9B}'),
        ],
    ),
    (
        '\u{06B3}',
        [
            Some('\u{FB96}'),
            Some('\u{FB98}'),
            Some('\u{FB99}'),
            Some('\u{FB97}'),
        ],
    ),
    ('\u{06BA}', [Some('\u{FB9E}'), None, None, Some('\u{FB9F}')]),
    (
        '\u{06BB}',
        [
            Some('\u{FBA0}'),
            Some('\u{FBA2}'),
            Some('\u{FBA3}'),
            Some('\u{FBA1}'),
        ],
    ),
    (
        '\u{06BE}',
        [
            Some('\u{FBAA}'),
            Some('\u{FBAC}'),
            Some('\u{FBAD}'),
            Some('\u{FBAB}'),
        ],
    ),
    ('\u{06C0}', [Some('\u{FBA4}'), None, None, Some('\u{FBA5}')]),
    (
        '\u{06C1}',
        [
            Some('\u{FBA6}'),
            Some('\u{FBA8}'),
            Some('\u{FBA9}'),
            Some('\u{FBA7}'),
        ],
    ),
    ('\u{06C5}', [Some('\u{FBE0}'), None, None, Some('\u{FBE1}')]),
    ('\u{06C6}', [Some('\u{FBD9}'), None, None, Some('\u{FBDA}')]),
    ('\u{06C7}', [Some('\u{FBD7}'), None, None, Some('\u{FBD8}')]),
    ('\u{06C8}', [Some('\u{FBDB}'), None, None, Some('\u{FBDC}')]),
    ('\u{06C9}', [Some('\u{FBE2}'), None, None, Some('\u{FBE3}')]),
    ('\u{06CB}', [Some('\u{FBDE}'), None, None, Some('\u{FBDF}')]),
    (
        '\u{06CC}',
        [
            Some('\u{FBFC}'),
            Some('\u{FBFE}'),
            Some('\u{FBFF}'),
            Some('\u{FBFD}'),
        ],
    ),
    (
        '\u{06D0}',
        [
            Some('\u{FBE4}'),
            Some('\u{FBE6}'),
            Some('\u{FBE7}'),
            Some('\u{FBE5}'),
        ],
    ),
    ('\u{06D2}', [Some('\u{FBAE}'), None, None, Some('\u{FBAF}')]),
    ('\u{06D3}', [Some('\u{FBB0}'), None, None, Some('\u{FBB1}')]),
];

/// The lam-alef ligatures: the alef that follows a lam, the isolated
/// ligature, and the final ligature.
pub(super) const LAM_ALEF: &[(char, char, char)] = &[
    ('\u{0622}', '\u{FEF5}', '\u{FEF6}'),
    ('\u{0623}', '\u{FEF7}', '\u{FEF8}'),
    ('\u{0625}', '\u{FEF9}', '\u{FEFA}'),
    ('\u{0627}', '\u{FEFB}', '\u{FEFC}'),
];
