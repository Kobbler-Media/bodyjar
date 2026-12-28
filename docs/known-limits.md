# Known limits

## Discs

- Discs must be decrypted. There is no AACS and no BD+ code, and there will be none. A disc that is still encrypted
  gives an `Encrypted` event and an error.
- No real disc with HDMV menus has been tried. They are tested with the discs from `tools/test-discs`, and with
  random discs against libbluray.
- The tests know one real BD-J disc. Others may use Java classes or habits that no test covers.
- `http://` works, `https://` does not.
- Image files cannot be opened on Windows.

## Not shown or played

- **The background around a shrunk film** needs a player that moves the film into its window. C players say that they
  do with `bodyjar_enable_events`. The others, like VLC, get a background only while no film plays.
- **Background pictures as MPEG stills.** PNG, JPEG and GIF work. An MPEG picture is reported to the program as
  one that failed to load.
- **Animated GIFs** show their first picture only.
- **Sounds from files.** The disc's own menu sounds (`sound.bdmv`) reach the player as events. A sound that a program
  loads from a file or from memory is accepted, but stays silent and ends at once.
- **Text subtitles** (TextST) are not drawn. Bitmap subtitles are.
- **3D.** The registers and classes are there, but there is only one picture and one plane for both eyes.
- **HDR.** Menu planes are always standard range.
- **The second video** (picture in picture) is left to the player, which gets events about it.

## Touch on BD-J menus

Menus that only know the arrow keys are steered by looking at the picture. That has limits:

- An item that grows when highlighted and then overlaps its neighbours is sometimes not found by a tap.
- A highlight that pulses can confuse it while the machine stalls, as a pause then looks like the end of a movement.
- A menu of two items that never says which one is highlighted cannot be told apart. The tap is reported as unsure.
- A page with a single item shows no arrow where its highlight is. It is found by the colour of the highlight, which has
  to be learned on another page first. Until then a tap on it can end on the page behind. The first tap also waits to
  see that an arrow moves nothing, which takes seconds on a slow device.
- Where the items are part of the film, only their highlight can be seen. A tap on nothing there moves the highlight
  about for a second or two before it is back where it was. A tap further than 12 pixels beside an item selects nothing.
- The head of an arrow at the end of a row, which no key lights, is not told from other things drawn there. A tap on it
  goes along the row and presses the arrow that turns it. That takes up to four seconds where the pictures slide slowly.
  A tap up to 40 pixels beside a head counts as on it if it is on nothing else. Only heads that get evenly narrower to
  a tip are known.
- When a page is closed for the first time by a tap on the bar below it, it is watched for 0.7 to 1.4 seconds whether the
  bar stays.
- The first tap on a page can take seconds on a slow device, because the page is learned with it. It takes longest where
  a list turns to its next page, slowly, when an arrow leaves the row.

In all these cases it is meant to select nothing rather than the wrong item. It is not certain: over 4,000
random simulated menus about one tap in 850 chose a wrong item, mostly where a decoration flew across them.

## Java

- There is no network. Programs for BD-Live are told that there is no connection.
- Class versions up to 52 (Java 8) load. Discs use older ones.
- Left out of the library on purpose: property listeners on AWT components, input methods, printing, desktop windows, transforms in
  `Graphics2D`, text attributes of fonts, `java.math.BigInteger` in colour models, certificate paths, and most
  of what Java 5 and 6 added. The exact lists, with reasons, are `missing.txt` and `java-missing-*.txt` in
  `crates/bdj-platform/tests/api`. A test keeps them right.
- The heap is limited to 256 MiB.
- The only built-in fonts are Liberation Sans, Serif and Mono. Fonts on the disc are used. Text in Chinese, Japanese or
  Korean needs a font on the disc, as fonts of the system are not looked for.
- Signatures of programs are not checked during playback, and all programs get the same rights. The code for signatures
  and permissions exists and is tested, but `Player` does not install a policy.

## C interface

- `bd_read_mpls`, `bd_read_mobj` and `bd_read_bdjo` always return NULL. Their structures are private to libbluray.
- The register functions (`bd_psr_read` and the like) exist so that programs link. They do nothing.
- `BD_EVENT_POPUP` is never sent for BD-J titles.
- The cache folder and the Java home are accepted as settings and ignored.
