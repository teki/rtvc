# rtvc

Nyelv: Magyar | [English](README.en.md)

Az `rtvc` egy nyílt forráskódú, több platformon futó emulátor a Videoton TV
Computerhez (TVC), az 1980-as évek magyar 8 bites otthoni és iskolai
számítógépéhez.

Az emulátor aktív fejlesztés alatt áll. Már futtat TVC 64K és 64K+ gépeket
billentyűzetkezeléssel, videóval, hanggal, kazettabetöltéssel, HBF/VT-DOS
lemezképekkel, snapshotokkal és natív asztali felülettel.

Próbáld ki a webes demót: [teki.one/rtvc](https://teki.one/rtvc/)

## A TVC-ről

A Videoton TV Computer, röviden TVC, egy magyar 8 bites otthoni és iskolai
számítógép volt, amelyet a Videoton gyártott az 1980-as évek második felében.
Z80 CPU-t, beépített BASIC-et, kazettás tárolást, külön szöveges mód helyett
grafikus megjelenítési módokat, valamint opcionális bővítéseket, például
floppy támogatást használt.

További történeti háttér a
[VIDEOTON TVC weboldalon](http://tvc.hu/html/tvc_attekintes.html) olvasható.

A gép felépítését a [TVC blokkvázlat](https://raw.githubusercontent.com/teki/rtvc/refs/heads/master/info/tvc-block-diagram.svg) mutatja, amely a
TVC hardverkönyv ábrái alapján készült. A hardver részletes leírása (memória,
I/O, időzítés, videó, hang, kazetta, csatlakozók) a
[TVC műszaki referenciában](info.hu/tvc.md) található.

## Funkciók

- TVC 64K és 64K+ gépváltozatok.
- ROM 1.2 és ROM 2.2 gépválasztás, opcionális VT-DOS/HBF kártyákkal és programmodullal.
- Gazdagépes fájlkártya: a BASIC `LOAD`/`SAVE` közvetlenül egy mappába dolgozik.
- Z80 CPU-emuláció FUSE és ZEX validációs tesztkészletekkel.
- MC6845-alapú videokimenet gyors képkockás és interleaved renderelési móddal.
- Natív billentyűzet-, video- és hangkezelés az asztali felületen.
- CAS és több fájlos `.tvt` szalagok (felvétellel), DSK lemezkép-támogatás.
- Snapshot mentés/betöltés `.rtvcsnap` és `.rtvcsnap.zip` formátumban.
- Teljes böngészős egui webalkalmazás, valamint könnyű snapshot-csomagok
  önálló demókhoz.
- TCP socket hibakereső natív GUI és headless használathoz.
- Kísérleti IDE projektekkel, Z80 assemblerrel, BASIC-kel, kép- és
  hangszerkesztővel.

## Letöltés

Töltsd le a legfrissebb kiadást a
[GitHub Releases oldalon](https://github.com/teki/rtvc/releases).

Release archívumok ezekhez érhetők el:

- Windows x64
- macOS x64
- macOS Apple Silicon
- Linux x64
- Linux arm64

Csomagold ki az archívumot, majd indítsd el:

- Windows alatt az `rtvc.exe` fájlt
- macOS alatt az `RTVC.app` alkalmazást
- Linux alatt a `./rtvc` programot

A Linux követelményeit az [Első indítás Linuxon](#első-indítás-linuxon) rész írja le.

A release csomagok tartalmazzák az emulátort, a ROM-fájlokat, mellékelt
programokat, a teljes angol és magyar dokumentációt az `info/` és `info.hu/`
könyvtárban, valamint a teljes böngészős verziót a `web/` könyvtárban.

### Parancssori segédprogramok

A Windows-, macOS- és Linux-csomag az alábbi kis segédprogramokat is tartalmazza. Windows
alatt `.exe` utótaggal a csomag gyökerében, macOS alatt a `bin/` könyvtárban,
Linux alatt a csomag gyökerében találhatók. A teljes opciólistát az adott program `--help` kapcsolójával lehet
megjeleníteni:

| Program | Feladat | Példa |
| --- | --- | --- |
| `rtvc-dsk` | TVC FAT12 lemezképek létrehozása, vizsgálata és módosítása. | `rtvc-dsk dir lemez.dsk` |
| `rtvc-asm` | Kis Z80 források fordítása TOML, CAS vagy nyers bináris formátumba. | `rtvc-asm --format cas demo.asm -o demo.cas` |
| `rtvc-c80` | (Kísérleti, fejlesztés alatt.) C80 források vagy projektleíró fordítása assemblyre, `rtvc-asm-v1` szegmensekre vagy nyers bináris formátumba. | `rtvc-c80 build main.c80 --origin 0x8000 --emit-asm out.asm` |
| `rtvc-basic` | Számozott TVC BASIC forrás fordítása CAS vagy nyers programbájtokká. | `rtvc-basic demo.bas -o demo.cas` |
| `rtvc-tocas` | `.bas`, `.asm` és `rtvc-asm-v1` TOML források fordítása melléjük írt `.cas` fájlokká. | `rtvc-tocas demo.bas helper.asm program.toml` |
| `rtvc-disasm` | Bináris vagy ROM-adatok visszafordítása újra lefordítható assembly forrássá. | `rtvc-disasm --origin C000H rom.bin -o rom.asm` |
| `rtvc-cas2wav` | TVC `.cas` fájlok vagy `.tvt` szalag átalakítása 44,1 kHz-es WAV fájllá egy valódi TVC-hez. | `rtvc-cas2wav a.cas b.cas kimenet.wav` |
| `rtvc-tape` | `.tvt` szalagok listázása, összeállítása és szétbontása. | `rtvc-tape build jatekok.tvt a.cas b.cas` |
| `rtvc-tap2toml` | ZX Spectrum TAP kazettakép átalakítása elemzési és portolási TOML formátumba. | `rtvc-tap2toml jatek.tap -o jatek.toml` |

Az assembler és disassembler szintaxisát és kimeneti formátumait az
[assembler referencia](info.hu/assembler.md) ismerteti. Az `rtvc-basic`
használatát a [TVC BASIC referencia](info.hu/basic.md#tokenizált-programformátum)
írja le. Az `rtvc-tocas` `.bas`, `.asm` és `rtvc-asm-v1` TOML fájlokat fordít
melléjük írt `.cas` képekké. A TOML-lapítás BASIC stubot vár `19EFH`-n.

### Első indítás macOS-en

A macOS alkalmazás ad hoc aláírást kap, nincs notarizálva. Ha a macOS blokkolja
letöltés után, töröld a böngésző által hozzáadott karantén jelölést a
kicsomagolt könyvtárról:

```bash
xattr -dr com.apple.quarantine rtvc-macos-arm64
```

Intel build esetén az `rtvc-macos-x64` könyvtárnevet használd. A parancs így a
parancssori segédprogramokról is eltávolítja a karanténjelölést.

A kiadási archívum terminálból is letölthető, ami általában elkerüli a
böngészős karantén jelölést:

```bash
curl -L https://github.com/teki/rtvc/releases/latest/download/rtvc-macos-arm64.zip | ditto -x -k - $HOME/Downloads/rtvc
```

### Első indítás Linuxon

A Linux buildek glibc 2.35 vagy újabb rendszeren futnak: Ubuntu 22.04,
Debian 12, Fedora 36 vagy újabb. Intel és AMD gépekre az `rtvc-linux-x64`,
64 bites ARM gépekre az `rtvc-linux-arm64` csomagot válaszd (az `uname -m`
parancs `x86_64` vagy `aarch64` értéket ír ki). Letöltés, kicsomagolás és
indítás terminálból:

```bash
curl -L https://github.com/teki/rtvc/releases/latest/download/rtvc-linux-x64.tar.gz | tar xz -C $HOME
```

```bash
cd $HOME/rtvc-linux-x64 && ./rtvc
```

Az emulátor X11-et vagy Waylandet és OpenGL-t használ, a hanghoz ALSA-t
(ezt a PipeWire és a PulseAudio is biztosítja), a megnyitás és mentés
ablakokhoz pedig `xdg-desktop-portal`-t. Asztali telepítésen ezek általában
mind megvannak. Minimális telepítésen a csomagkezelővel pótolhatók, például
Ubuntun vagy Debianon:

```bash
sudo apt install libasound2t64 libgl1 libxkbcommon0 xdg-desktop-portal-gtk
```

Debian 12 és Ubuntu 22.04 alatt a hangcsomag neve `libasound2`. 3D-gyorsítás
nélküli virtuális gépen a terminálban megjelenő `libEGL` és `MESA`
figyelmeztetések ártalmatlanok: az emulátor szoftveres megjelenítésre vált.

## Az emulátor használata

A natív alkalmazás menüket ad a géptípus kiválasztásához, kazetta- vagy
lemezképek betöltéséhez, snapshotok mentéséhez és betöltéséhez,
valamint képernyőmentések mentéséhez. Az alapértelmezett játéknézet (Play
view) csak a TVC képernyőjét mutatja. A dokkolható panelek a **View >
Developer view** menüponttal kapcsolhatók be; a **View > Panes** alatt
egyenként nyithatók és zárhatók, a **View > Layout > IDE** vagy **Debug**
pedig visszaállít egy kész elrendezést. A `Ctrl+1` a játéknézet, a `Ctrl+2` a
debugger, a `Ctrl+3` az IDE, a `Ctrl+4` a fájlkezelő; böngészőben a
`Ctrl+Shift+1`–`4` használható, mert a Windowsos és linuxos böngészők a
`Ctrl+1`–`4` billentyűkkel lapot váltanak. A TVC billentyűzetének
használatához kattints a Screen panelre, felengedéséhez nyomd meg az Escape
billentyűt.

A **View > Layout > Debug** megnyitja a beépített CPU-, disassembly-, memória-,
töréspont-, BASIC 1.2 ROM-szimbólum-, esemény-, képernyő- és I/O-napló
paneleket. A hibakereső a natív és a teljes böngészős alkalmazásban is
elérhető; a panelek külön is megnyithatók a **View > Panes** menüből.

Támogatott felhasználói fájlok:

| Fájltípus | Cél |
| --- | --- |
| `.cas` | TVC kazettakép: egy fájl. |
| `.tvt` | TVC-szalag (TZX): több fájl, mint egy kazettán. |
| `.dsk` | Floppy lemezkép HBF/VT-DOS használathoz. |
| `.zip` | Programarchívum, amely `.cas` vagy `.dsk` fájlt tartalmaz. |
| `.rtvcsnap` | Nyers rtvc snapshot. |
| `.rtvcsnap.zip` | Tömörített rtvc snapshot. |

A snapshot a legegyszerűbb módja az aktuális gépállapot megőrzésének. A natív
alkalmazás tud tömörített `.rtvcsnap.zip` fájlokat menteni, `.rtvcsnap` és
`.rtvcsnap.zip` fájlokat betölteni, és közvetlenül snapshot-útvonalról indulni.

### Szalagok

TVC-n a **Devices > Tape** panel `.cas`, `.zip` és `.tvt` fájlokat nyit meg.
A `.tvt` egy kazettához hasonlóan több fájlt tartalmaz; a `.cas` fájlokból és
egy ZIP `.cas` fájljaiból egy szalag lesz. Az **On this tape**
listában egy kattintás a fájlhoz tekeri a szalagot, az **Extract** `.cas`-ként
menti a fájlt, a **Save as...** pedig a szalagot `.tvt`-ként. Az **Inject**
a memóriába írja a programot, a **Reboot + inject** előbb a BASIC promptig
indítja újra a gépet.

A **Record** lenyomja a REC és a PLAY gombot: a `SAVE` és az `OPEN OUTPUT` a
szalag pozíciójától ír, és felülírja az utána következőket (ha nincs szalag,
üres szalag kerül be). Utána a szalagot a **Save as...** menti el. Az rtvc
rákérdez, mielőtt egy mentetlen felvételt vagy lemezt kivesz vagy lecserél, de
kilépéskor nem.

### Gazdagépes fájlok

A **Host files** bővítőkártya a programokat kazetta helyett a számítógéped egy
mappájába menti, és onnan tölti be. A **Machine > Machine
settings...** ablakban egy üres csatlakozónál (például `ex1`) válaszd a **Host
files** kártyát, majd nyomd meg a **Save and reboot** gombot.
A gépazonosítóban ekkor megjelenik az `ex1:hostfile` rész. A kártya
induláskor magát teszi meg betöltő-mentő eszköznek, így a BASIC `LOAD "NÉV"`
és `SAVE "NÉV"` utasításai és a többi kazettás parancs a mappát használják a
kazetta helyett. A **Devices** panel, amelyet az állapotsor is megnyit,
mutatja, melyik eszköz az aktív, és ott lehet váltani a kazetta, a VT-DOS és a
mappa között; a **Machine settings...** ablak **Device after reset** sora a
választást reset után is megtartja:

- `SAVE "HELLO"` a `hello.cas` fájlt írja, amely szabályos CAS kép, így
  kazettaként is betölthető.
- `LOAD "HELLO"` a `hello.cas` fájlt olvassa, vagy a pontosan `hello` nevű
  fájlt. A nevek összevetése kis- és nagybetűtől független.
- A kiterjesztéssel megadott név, például `SAVE "HELLO.BIN"`, változatlan
  marad, és a fájl a 128 bájtos CAS-tárolóblokk nélkül kerül mentésre.

A kártya egy mappát szolgál ki az rtvc gyökérmappájában (alapértelmezésben
`~/Documents/rtvc`, a **Devices** panelen a kártya
**Choose root folder...** gombjával módosítható): a megnyitott IDE-projekt mappáját, projekt nélkül az
`A` mappát. A név elején álló `A:` vagy `B:` figyelmen kívül marad. A korábbi
változatok mappája (`files/`, vagy a `host_file_dir` beállítás) projekt
nélkül továbbra is használatban marad. A böngészős változat a böngészőben
tárolja a fájlokat, és ugyanitt **Upload file...** és
**Download** pontot kínál. Az alapértelmezett eszköz beállításának változása
újraindítás (reset) után lép életbe.

### IDE és projektek

Részletesen az [IDE használati útmutatója](info.hu/ide.md) írja le.
Röviden: fejlesztői nézetben a **View > Layout > IDE** (vagy **View > Panes > IDE**)
nyitja meg a kódszerkesztőt. A programok **projektekben** élnek: a
gyökérmappa egy mappájában, egy `project.toml` fájllal:

```toml
name = "Hello"
entry = "main.asm"                     # ezt fordítja a Build és a Run
machine = "64kplus,tvc12,ex1:hostfile" # ezt a gépet indítja a Run
run = "inject"                         # vagy "load": LOAD "MAIN" a mappából
```

A **Project > New project...** kezdő `main.asm` vagy `main.bas` fájllal hoz
létre projektet, a **Make project from folder** egy meglévő mappát tesz
projektté. A **Run** (`Ctrl+R`, böngészőben `Ctrl+Enter`) lefordítja a
belépési fájlt, a Buildhez hasonlóan mellé írja a `main.cas` fájlt,
hidegindítja a projekt gépét (a behelyezett kazetta és lemezek maradnak),
betölti a programot, és begépeli a `RUN` parancsot. A Run
melletti menü **Run full screen** pontja a paneleket is elrejti. A **Build**
(`Ctrl+B`) a belépési fájl mellé írja a `main.cas` fájlt, így a TVC-n
`LOAD "MAIN"` tölti be. A **Machine > Use current machine for project** a
beállított gépet teszi a projekt gépévé. A `...` menüben választható a
belépési fájl, átszámozható a BASIC, és indítható egy `.dsk`; a bináris
fájlok hexanézetben nyílnak meg. Assembly fordítás után a hibakereső a
program címkéit is mutatja.
A `.gfx` fájl képszerkesztőben nyílik meg (toll, vonal, téglalap, kitöltés,
kijelölés és mozgatás másolással és beillesztéssel, a TVC palettája és
módjai, valamint **Grab screen**, amely a TVC képernyőjét veszi át
sprite-ként); az assembly az `INCGFX "ship.gfx"` sorral húzza be a spriteokat
(lásd [info.hu/assembler.md](info.hu/assembler.md)). A `.sfx` fájl
hangszerkesztőben nyílik meg: egy hangeffekt hangjai és hangerői lépésenként
rajzolhatók, az emulált hangáramkörön lejátszhatók, és BASIC `SOUND`
sorokként másolhatók; az assembly az `INCSFX "jump.sfx"` sorral húzza be az
effekteket, egy rövid lejátszórutinnal együtt (lásd
[info.hu/assembler.md](info.hu/assembler.md)).

A **File > File Manager...** két panelen mutatja a gyökérmappát. A `.dsk`
lemezképeket mappaként nyitja meg, így a meghajtómappák és a lemezképek között
fájlok másolhatók (F5 másolás, F6 mozgatás, F8 törlés, Tab: panelváltás).

## Futtatás forrásból

Telepíts egy friss Rust toolchaint, majd futtasd:

```bash
cargo run --bin rtvc
```

Indítás adott géppel és gyors rendszerindítással:

```bash
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 --fast-boot
```

A `--machine` (`-m`) erre az egy futásra választ gépet, ugyanazzal az
azonosítóval, mint a `machine_type` az `rtvc.toml`-ban: modell (`64k` vagy
`64kplus`), BASIC ROM (`tvc12`, `tvc22`), majd a kártyák (`ex<slot>:<kártya>`)
és a cartridge (`cart:<név>`), vesszővel elválasztva. A `--fast-boot` erre a
futásra bekapcsolja a gyors rendszerindítást: a gép azonnal a BASIC promptnál
áll. Egyik sem kerül mentésre.

Média betöltése indításkor:

```bash
# Floppy lemezkép csatlakoztatása
cargo run --bin rtvc -- -d utvonal/lemez.dsk

# Kazetta csatlakoztatása standard betöltéshez
cargo run --bin rtvc -- -t utvonal/kazetta.cas

# Kazetta közvetlen memóriába töltése
cargo run --bin rtvc -- -i utvonal/kazetta.cas
```

A `-i` előbb a BASIC promptig indítja a gépet, majd betölti a programot; nem
nulla CAS autostart bájt esetén begépeli a `RUN`-t is. A kevert (kísérleti,
fejlesztés alatt álló) C80 példákhoz:

```bash
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 -i info/c80/out/pong.cas
```

Forrásból futtatáskor helyezd a ROM-fájlokat a `roms/` könyvtárba. Az
opcionális programarchívumok és médiafájlok a `progs/` könyvtárba kerülhetnek.

## Webes emulátor

A release archívum tartalmazza az emulátor teljes böngészős verzióját.
Használatához szolgáld ki a `web/` könyvtárat, majd nyisd meg böngészőben:

```bash
cd web
python -m http.server 8000
```

Fejlesztők ugyanezt a webalkalmazást így építhetik és szolgálhatják ki helyben:

```bash
cargo install wasm-bindgen-cli --version 0.2.130
# A webes csomag felépítése a docs/ könyvtárba
cargo xtask bundle-web-full docs
# A docs/ könyvtár kiszolgálása (macOS/Linux alatt)
python scripts/serve_docs.py
# Vagy a docs/ könyvtár kiszolgálása (Windows alatt)
scripts\serve_docs.bat
```

A natív és webes **File** menü TVC Gamebase böngészőt is tartalmaz. A katalógus,
a képernyőképek és a kiválasztott játékarchívum igény szerint töltődik le. A
névszűrő nem érzékeny a kis- és nagybetűkre, a magyar ékezetes magánhangzókat
pedig az ékezet nélküli megfelelőikkel azonosként kezeli; az ablak az Escape
billentyűvel zárható be. A webes emulátor helyi CAS, DSK, ZIP és snapshot
fájlokat is meg tud nyitni. A `docs/bundled/` könyvtárba tett CAS, DSK vagy
ZIP fájlok a `cargo xtask bundle-web-full docs` futtatásakor bekerülnek a webes
csomagba, és a **Devices** panelen jelennek meg; nagy lemezképekhez érdemes ZIP-et
használni. Telefonon és táblagépen képernyős botkormány
(iránykereszt, Fire, Acc) jelenik meg, amely a botkormány gombbal elrejthető,
és mindkét webes változat kezeli a Bluetooth- vagy USB-játékvezérlőket is
(egy gombnyomás után jelennek meg); a `?joy=9` URL-paraméter a második
botkormány-csatlakozóra teszi őket. A kisebb beállítások `localStorage`-ba kerülnek; a
legutóbbi kazetta- és lemezadatok IndexedDB-ben tárolódnak. A Gamebase
média az rtvc gyökérmappájának `gamebase/` mappájába kerül (asztali gépen
`~/Documents/rtvc`, a weben a böngésző tárhelye).

Gamebase program indításakor az emulátor automatikusan elindít egy tiszta TVC
1.2 VT-DOS gépet a BASIC promptig, csatlakoztatja vagy
injektálja a médiát, elindítja az emulációt, majd CAS esetén beírja a `RUN`,
DSK esetén pedig a `LOAD "*"` parancsot. Ha egy CAS, DSK vagy ZIP fájlt az
emulátor ablakára húzol, ugyanígy indul; a ráhúzott snapshotok közvetlenül
töltődnek be.

### Programra mutató link készítése

A webes emulátor címéhez fűzött `?run=<fájl>` paraméterrel olyan link
készíthető, amely az oldal megnyitásakor rögtön elindítja a programot:

```text
https://teki.one/rtvc/?run=https://example.com/mygame.cas
https://teki.one/rtvc/?run=https://example.com/mydisk.dsk
```

A `<fájl>` lehet URL, az oldalhoz képest relatív útvonal, vagy a webes
csomaghoz mellékelt fájl neve (`?run=lasersqd_tvc.zip`). A folytatás a fájl
típusától függ:

- `.cas`: a memóriába töltődik, és a `RUN` paranccsal indul.
- `.dsk`: az A: meghajtóba kerül, és a `LOAD "*"` paranccsal indul.
- `.zip`: a benne lévő első `.rtvcsnap`, ennek hiányában az első `.cas` vagy
  `.dsk` fájl indul el.
- `.rtvcsnap`, `.z80`: a mentett állapot közvetlenül töltődik be.

Más webhelyen lévő fájlnak `https` címen kell elérhetőnek lennie, és a
kiszolgálónak engedélyeznie kell a más eredetű (CORS) kéréseket az
`Access-Control-Allow-Origin` fejléccel, különben a böngésző letiltja a
letöltést. A `raw.githubusercontent.com` linkek működnek, a GitHub release
letöltések általában nem.

Ha a fájl URL-je `&`, `#`, `+`, `%` karaktert vagy szóközt tartalmaz,
URL-kódolni kell, JavaScriptben például az `encodeURIComponent(fileUrl)`
hívással. A Gamebase programjainál a részletek panelen kész `Web:` link
található.

## Fejlesztői jegyzetek

Hasznos parancsok:

```bash
cargo build
cargo run --bin fuse_test
cargo run --bin perf_test
```

A socket hibakereső natív GUI-val és headless módban is használható:

```bash
# Natív UI hibakeresővel a 8089-es porton
cargo run --bin rtvc -- -p 8089

# Headless emulátor hibakeresővel a 8080-as porton
cargo run --bin rtvc -- -H -p 8080
```

A teljes fejlesztési munkafolyamathoz lásd:
[.agents/skills/development/SKILL.md](.agents/skills/development/SKILL.md).

## Dokumentáció

- [Az IDE használata](info.hu/ide.md) — a gyökérmappa és a
  beállításfájl, a fájlkezelő, a projektek, valamint BASIC, assembly, zene és
  grafika a beépített IDE-ben.
- [C80 nyelvleírás (angol)](info/c80.md) — **fejlesztés alatt:** a C80
  kísérleti, előzetes értesítés nélkül változhat.
- [C80 tutorial (angol)](info/c80/tutorial.md) — fejlesztés alatt.
- [rtvc assembler referencia](info.hu/assembler.md)
- [Az rtvc implementációja és használata (angol)](info/rtvc.md)
- [TVC műszaki referencia](info.hu/tvc.md) — a gép részletes leírása
  emulátorszerzőknek és alacsony szintű programozóknak: memória, I/O,
  megszakítások, videó, hang, kazetta, csatlakozók és firmware.
- [TVC BASIC referencia (magyar)](info.hu/basic.md)
- [VT-DOS kompatibilis floppy diszkes rendszer (magyar)](info.hu/vt-dos.md)
- [Snapshotformátum és webes csomagok (angol)](info/rtvc.md#snapshot-format)
- [Socket hibakereső (angol)](info/rtvc.md#tcp-debugger)
- [Könyvek](books/README.md): három klasszikus TVC-könyv a szkennelt
  oldalakkal összeolvasott, javított Markdown-kiadásban:
  - Kaszanyiczki László: [*A Videoton TV-Computer ROM listája*](books/tvc_rom-kaszanyiczki.md)
    (a rendszer-ROM kommentált listája);
  - Benedek–Monok: [*TV-Computer hardver*](books/tvchardver/tvchardver.md),
    kapcsolási rajzokkal, idődiagramokkal, táblázatokkal és hibajegyzékkel;
  - Videoton: [*TV-Computer kezelési útmutató*](books/kezelesiutmutato/kezelesiutmutato.md),
    a géphez adott kezelési útmutató csatlakozókiosztásokkal, hangtáblázattal és
    billentyűkód-táblázatokkal.

## Közreműködés

Hibajegyeket és pull requesteket szívesen fogadunk. Az
emulátorpontossági jelentések akkor a leghasznosabbak, ha tartalmaznak egy kis
reprodukciót: géptípust, médiafájlt, snapshotot, a TVC-n beírt parancsot,
valamint minden releváns port- vagy interruptnaplót.

Kérjük, az emulátor viselkedését érintő változtatásokat ahol ésszerű, fedd le
célzott tesztekkel, és frissítsd az `info/` dokumentációt, ha a TVC
viselkedése, az alaparchitektúra, a snapshotformátum, a médiakezelés vagy a
buildfolyamat változik.

## Köszönetnyilvánítás

Az `rtvc` a korábbi [teki/jstvc](https://github.com/teki/jstvc) JavaScript
implementáció portolásából indult. A CPU-tesztelési folyamat nyilvános Z80
validációs anyagokat használ, például FUSE és ZEX tesztprogramokat. A projekt
történeti TVC hardverinformációkra és megőrzési anyagokra is támaszkodik.

A zeneszerkesztő és az assembler háromcsatornás zenelejátszója (`3ch_adsr`)
Szalontai Béla (Fast & Force) munkája, a 2024-es *Többcsatornás hanggeneráló
programcsomag* része, rtvc-asm-re portolva a
[coding/lib/tvc3ch_adsr.inc](coding/lib/tvc3ch_adsr.inc) fájlban.

## Licenc

Az emulátor kódja az [MIT licenc](LICENSE) alatt érhető el. A `3ch_adsr`
lejátszó © 2023-2024 Szalontai Béla, szintén MIT licenc alatt; a licencszöveg
a [coding/lib/tvc3ch_adsr.inc](coding/lib/tvc3ch_adsr.inc) fájlban van.

A ROM-ok, kazetta- és lemezképek, snapshotok, képernyőmentések, kézikönyvek és
más történeti vagy harmadik féltől származó gépanyagok megőrzési,
kompatibilitástesztelési vagy kényelmi céllal szerepelhetnek a projektben.
Ezekre nem vonatkozik az MIT licenc, hacsak ez nincs külön jelezve.
