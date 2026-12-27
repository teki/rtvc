# Az rtvc IDE használata

Az rtvc-be egy kis fejlesztőkörnyezet van építve: fájlkezelő, projekteket
kezelő kódszerkesztő, valamint TVC-grafika-, hangeffekt- és zeneszerkesztő.
Megírod a programot, megnyomod a **Run** gombot, és egy pillanat múlva már fut
az emulált TVC-n. Ez az útmutató leírja, hol vannak a fájljaid, és hogyan
használhatod az egyes részeket.

Az rtvc felülete angol nyelvű, ezért a menük és gombok neve itt is angolul
szerepel, **félkövéren**.

Az IDE-t a `Ctrl+3` nyitja meg, vagy kapcsold be a **View > Developer view**
menüpontot, és válaszd a **View > Layout > IDE** elrendezést. Az IDE panel bal
oldalt van, a TVC képernyője (Screen) és az IO Log jobb oldalt. A **View >
Panes** menüben egyenként nyithatók és zárhatók a panelek.

Négy billentyű vált a nézetek között, minden rendszeren Ctrl-lal, macOS alatt
is:

| Billentyű | Nézet |
| --- | --- |
| `Ctrl+1` | játéknézet (Play view): csak a TVC képernyője |
| `Ctrl+2` | a debugger: képernyő, CPU, visszafejtett kód, memória és a többi |
| `Ctrl+3` | az IDE |
| `Ctrl+4` | megnyitja vagy bezárja a fájlkezelőt |

Windowson és Linuxon a böngészők a `Ctrl+1`–`4` billentyűkkel lapot váltanak;
ott használd a `Ctrl+Shift+1`–`4` billentyűket. Ezek minden változatban
működnek.

![Az IDE: bal oldalt egy BASIC program, jobb oldalt a kimenete a TVC képernyőjén, alatta az IO Log](../info/images/ide-overview.png)

Tartalom:

- [Hol mi van](#hol-mi-van)
- [A fájlkezelő](#a-fájlkezelő)
- [Projektek](#projektek)
- [BASIC](#basic)
- [Assembly](#assembly)
- [Hangeffektek és zene](#hangeffektek-és-zene)
- [Grafika](#grafika)
- [Billentyűparancsok](#billentyűparancsok)

## Hol mi van

### A gyökérmappa

Minden fájlod egyetlen mappában van, az **rtvc gyökérmappájában**. Az IDE, a
fájlkezelő és a TVC Host files kártyája is ezen belül dolgozik, és semmi sem
nyúl ki belőle.

| Változat | Gyökérmappa |
| --- | --- |
| Asztali | a saját mappád `Documents/rtvc` mappája (például `C:\Users\te\Documents\rtvc` vagy `/Users/te/Documents/rtvc`) |
| Böngésző | magában a böngészőben tárolva, csak ehhez az oldalhoz |

Ha az asztali változatban másik mappát szeretnél, tegyél a gépbe egy **Host
files** kártyát (lásd lent), és válaszd a **Devices** menüben a kártya
almenüjének **Choose root folder...** pontját. A választott mappát az rtvc megjegyzi. Egyetlen
futtatáshoz indítsd az rtvc-t a `--root-dir <mappa>` kapcsolóval; ezt a mappát
nem jegyzi meg.

A böngészőben a fájlok a böngésző tárhelyén maradnak: ha törlöd az oldal
adatait, velük együtt törlődnek. A fájlkezelő **Upload** és **Download**
gombjával vihetsz be és hozhatsz ki fájlokat; amit meg akarsz tartani, azt
töltsd le.

Egy szokásos gyökérmappa:

```text
rtvc/
  A/                  amit a TVC ment, ha nincs megnyitott projekt
  hello/              egy projekt
    project.toml      a projekt beállításai
    main.asm          a program
    main.cas          a Build és a Run írja
    main.toml         címkék és sorcímek (csak assemblynél)
    ship.gfx          egy kép
    tune.mus          egy dal
  games/laser/        projektek almappában is lehetnek (legfeljebb három szint mélyen)
  gamebase/           a Gamebase böngészőből indított programok
  disks/work.dsk      egy lemezkép (a fájlkezelő mappaként nyitja meg)
```

A mappák akkor jönnek létre, amikor először kerül beléjük valami, ezért egy új
gyökérmappa üresen indul.

### A host mappa: ahonnan a TVC tölt és ahová ment

A **Host files** bővítőkártyával a BASIC `LOAD` és `SAVE` parancsa kazetta
helyett a számítógéped egy mappáját használja. A **Machine > Machine
settings...** ablakban teheted be: egy üres csatlakozónál, például `ex1`,
válaszd a **Host files** kártyát, majd nyomd meg a **Save and reboot** gombot. Az új projektek gépeiben már benne van.

A kártya egy mappát szolgál ki, a **host mappát**:

- megnyitott projektnél a projekt mappáját;
- projekt nélkül a gyökérmappa `A` mappáját.

Megnyitott projektnél tehát a TVC-n kiadott `SAVE "TEST"` a projekt mappájába
írja a `test.cas` fájlt, a `LOAD "MAIN"` pedig betölti a Build által oda írt
programot. A kis- és nagybetű nem számít. A kiterjesztéses név, például
`SAVE "SCORES.DAT"`, ilyen nevű közönséges fájlként kerül a mappába. Az
állapotsor és a **Devices** menü mutatja, melyik eszközt használja a `LOAD` és
a `SAVE`, és itt lehet váltani a kazetta, egy lemezmeghajtó és a host mappa
között.

### A beállításfájl: rtvc.toml

Az asztali változat egy kis szövegfájlban, az `rtvc.toml`-ban tartja a
beállításait. Ha abban a mappában, ahonnan az rtvc-t indítod, van ilyen fájl,
azt olvassa; különben a program mellettit. macOS alatt ez az alkalmazáscsomagon
belül van, az `rtvc.app/Contents/MacOS` mappában. Az ablakelrendezés mellé
kerül, `rtvc-workspace.json` néven. A böngészős változat mindkettőt a böngésző
tárhelyén tartja.

Az `rtvc.toml`-t nem kell kézzel szerkesztened: minden beállítás a menükből
változtatható, és az rtvc minden változáskor újraírja a fájlt. Így néz ki:

```toml
machine_type = "64kplus,tvc12,ex1:hostfile"   # Machine menü
video_model = "interleaved"                   # Machine > Video
fast_boot = true                              # Machine > Fast boot
warp_loading = false                          # teljes sebesség kazettatöltés közben
root_dir = "/Users/te/Documents/rtvc"         # Choose root folder...
default_device = "ex1"                        # Devices > Make default after reset
project = "hello"                             # a megnyitott projekt
project_file = "hello/main.asm"               # az IDE-ben nyitott fájl
run_full_screen = false                       # Run > Always run full screen

[tape]
loaded = false
recent = ["/Users/te/Downloads/game.cas"]

[disk]
loaded = false
recent = ["games/disk1.zip"]
```

A gépazonosító megadja a memóriát (`64k` vagy `64kplus`), a BASIC változatát
(`tvc12` vagy `tvc22`), az egyes bővítőhelyek kártyáját (`ex0:vtdos12` a VT-DOS
lemezkártya, `ex1:hostfile` a Host files kártya), és egy esetleges cartridge-et
(`cart:név`). Ha a fájl elromlik, töröld: az rtvc az alapbeállításokkal indul,
és újat ír.

## A fájlkezelő

A **File > File Manager...** (`Ctrl+4`) két egymás melletti panelen mutatja a
gyökérmappát, a Norton Commander stílusában. A másolás és az áthelyezés az
egyik panelből a másikba történik. Itt rendezheted a projekteket, gyűjtheted a
fájlokat, és viheted fel őket lemezképre, vagy hozhatod le róla.

Mindegyik panel egy mappát mutat. Az aktív panel az, amelyikben a kurzor van;
a **Tab** vált a panelek között.

![A fájlkezelő: bal oldalt egy projekt mappája, jobb oldalt egy új lemezkép, benne egy átmásolt programmal](../info/images/file-manager.png)

| Billentyű | Gomb | Művelet |
| --- | --- | --- |
| Nyilak, Page Up/Down, Home, End | | a kurzor mozgatása |
| Enter | | mappa megnyitása, vagy `.dsk` lemezkép megnyitása mappaként |
| Backspace, vagy Enter a `..` soron | | egy szinttel feljebb |
| Insert vagy Szóköz | | fájl kijelölése (több kijelölt fájl együtt másolható, helyezhető át vagy törölhető) |
| F3 | **F3 View** | a fájl megtekintése szövegként vagy hexa listaként |
| F5 | **F5 Copy** | másolás a másik panel mappájába |
| F6 | **F6 Move** | áthelyezés a másik panel mappájába |
| Shift+F6 | **Shift+F6 Rename** | átnevezés |
| F7 | **F7 Folder** | új mappa |
| F8 vagy Delete | **F8 Delete** | törlés (előtte rákérdez) |
| Escape | | a fájlkezelő bezárása |

További gombok:

- **New DSK**: üres lemezképet készít, VT-DOS-hoz előkészítve.
- **Upload**: fájlokat hoz be a számítógépedről az aktuális mappába. Ezzel
  veheted fel a letöltött programokat, böngészőben pedig bármilyen fájlt.
- **Download**: a kijelölt fájlokat (vagy a kurzor alattit) a számítógépedre
  menti. Böngészőben több fájl egyetlen `rtvc-files.zip` fájlként érkezik.

### Lemezképek

A `.dsk` fájl mappaként nyílik meg. Ugyanúgy másolhatsz bele és ki belőle,
mint mappák között, így egy lefordított programot felvihetsz egy VT-DOS-lemezre,
vagy levehetsz egy programot a lemezről, hogy dolgozz rajta. Néhány szabály a
lemezformátumból adódik:

- A lemezen nincsenek almappák, ezért mappát nem lehet rá másolni.
- A lemezen DOS-nevek vannak: legfeljebb 8 karakter, pont és még 3. A
  hosszabb neveket másoláskor lerövidíti.

### Amihez a fájlkezelő nem nyúl

Bizonyos dolgokat a TVC éppen használ, ezeket a fájlkezelő védi:

- magát a host mappát nem lehet törölni, áthelyezni vagy átnevezni (a benne
  lévő fájlokat igen);
- a meghajtóban lévő lemezképet nem lehet törölni vagy áthelyezni, és nem
  lehet rá másolni.

Előbb vedd ki a lemezt a meghajtóból (Devices menü). A TVC által mentett
fájlok egy másodpercen belül megjelennek a panelekben, így láthatod, ahogy egy
`SAVE` megérkezik.

### Mit kezdj a talált fájlokkal

| Fájl | Mi ez | Mit kezdj vele |
| --- | --- | --- |
| `.bas` | BASIC forrásszöveg | Nyisd meg az IDE-ben; Run vagy Build |
| `.asm`, `.inc`, `.z80` | assembly forrás | Nyisd meg az IDE-ben; fordítsd le a projekt belépési fájlját |
| `.gfx` | kép (sprite-ok) | a képszerkesztőben nyílik meg |
| `.sfx` | hangeffektek | a hangszerkesztőben nyílik meg |
| `.mus` | dal | a zeneszerkesztőben nyílik meg |
| `.cas` | TVC program, ahogy a `SAVE` írja | `LOAD` a host mappából, vagy **File > Load Tape...** |
| `.tvt` | több programot tartalmazó kazetta | **Devices > Tape** |
| `.dsk` | lemezkép | nyisd meg a fájlkezelőben, vagy az IDE-ben **...** > **Boot this disk** (VT-DOS kártya kell hozzá) |
| `.zip` | programarchívum | a **File > Load Tape...** vagy **Load Disk...** a benne lévő `.cas` vagy `.dsk` fájlt veszi |
| `.toml` | `project.toml`, vagy a Build által írt címkék | szöveg; lásd [Projektek](#projektek) |

Egy `.cas`, `.dsk`, `.zip` vagy snapshot fájlt az rtvc ablakára húzva is
elindíthatsz.

## Projektek

A **projekt** a gyökérmappa egy olyan mappája, amelyben van `project.toml`
fájl. A programhoz tartozó minden a mappájában van: a források, a képek, a
dalok és a Build által írt fájlok. Csak projektet lehet lefordítani és
futtatni.

### Projekt létrehozása és megnyitása

Az IDE eszközsorának első gombja a **Project** menü. Megnyitott projektnél a
projekt nevét mutatja.

![A Project menü; az Open project a gyökérmappa projektjeit listázza](../info/images/project-menu.png)

- **New project...**: bekéri a mappa nevét, és hogy a program assembly vagy
  BASIC legyen. Létrehozza a mappát egy `project.toml` fájllal és egy kezdő
  `main.asm` (egy sort kiíró, majd a BASIC-be visszatérő program) vagy
  `main.bas` (egyetlen `PRINT` sor) fájllal. Nyomd meg a **Run** gombot, és
  látod, ahogy fut.
- **Open project**: a gyökérmappa összes projektjét listázza.
- **Make project from folder** (az Open project menüben): egy meglévő mappádat
  teszi projektté. A belépési fájlt maga választja: `main.asm`, `main.bas`, vagy
  a mappa egyetlen forrásfájlja.
- **Open file**: a gyökérmappa bármely fájlját megnyitja szerkesztésre, a
  projekt elhagyása nélkül. Az ilyen fájlt sosem fordítja le.
- **Close project**: bezárja a projektet.

Az rtvc megjegyzi a megnyitott projektet és fájlt, és a következő indításkor
újra megnyitja őket.

### project.toml

```toml
name = "Laser Squad"                    # a Project menüben látszik
entry = "main.asm"                      # ezt fordítja a Build és a Run
machine = "64kplus,tvc12,ex1:hostfile"  # ezt a TVC-t indítja a Run
run = "inject"                          # vagy "load"
```

Minden sor elhagyható. A fájlt az IDE-ben bármely más fájlhoz hasonlóan
szerkesztheted; a megjegyzéseid megmaradnak, amikor az rtvc módosítja.

- `name`: ha nincs megadva, a mappa nevét használja.
- `entry`: a program fő fájlja (belépési fájl), egy `.asm` vagy `.bas` fájl a
  projekt mappájában. A Build és a Run mindig a belépési fájlt fordítja,
  bármelyik fájl van is megnyitva. Módosításához nyiss meg egy fájlt, és
  válaszd a **...** > **Set as entry file** pontot.
- `machine`: a Run által indított gép, gépazonosítóként (lásd
  [rtvc.toml](#a-beállításfájl-rtvctoml)). Alapértelmezés: 64K+ TVC BASIC
  1.2-vel és Host files kártyával. Módosításához állítsd be a gépet a
  **Machine > Machine settings...** ablakban, majd válaszd a **Machine > Use current machine for** (a projekt
  neve) pontot.
- `run`: hogyan kerül a program a gépbe a Run-nál. Az `inject`
  (alapértelmezés) közvetlenül a memóriába írja. A `load` begépeli a
  `LOAD "MAIN"` parancsot, így a TVC maga tölti be a host mappából, ahogy egy
  felhasználó tenné; ehhez Host files kártya kell a gépbe.

### Az eszközsor

| Vezérlő | Mit csinál |
| --- | --- |
| Project menü | projekt létrehozása, megnyitása, bezárása; más fájlok megnyitása |
| Fájlválasztó | a projekt mappájának fájljai; az almappák helyben nyílnak meg; a `*` jelöli a mentetlen változást |
| **New** | új fájl a projektben: adj neki nevet, például `game.bas`, `game.asm`, `ship.gfx`, `jump.sfx` vagy `tune.mus` |
| **Save** | menti a fájlt (`Ctrl+S`) |
| **Run** | lefordítja és futtatja a belépési fájlt (`Ctrl+R`) |
| `⏷` a Run mellett | **Run full screen** és **Always run full screen** (futtatás teljes képernyőn) |
| **Build** | futtatás nélkül fordítja a belépési fájlt (`Ctrl+B`) |
| **...** | **Set as entry file** (belépési fájl), **Renumber** (BASIC átszámozása), **Boot this disk** (`.dsk`: a 0-s meghajtóba teszi és újraindít; VT-DOS kártya kell hozzá) |
| **Text** / **Image** / **Sound** / **Music** | váltás a szerkesztő és a fájl szövege között |

A sor jobb szélén látszik a belépési fájl, a nyelv, valamint a kurzor sora és
oszlopa.

![A fájlválasztó a projekt mappájának fájljait listázza](../info/images/file-list.png)

### Build és Run

A **Build** elment minden módosított fájlt, majd TVC programmá fordítja a
belépési fájlt, és mellé írja: a `main.asm`-ból `main.cas` lesz, egy
kazettakép, amelyet a TVC-n a `LOAD "MAIN"` tölt be. Assemblynél a `main.toml`
fájlt is megírja: a program címkéit és minden forrássor címét. Az állapotsor
mutatja a méreteket.

A **Run** ugyanígy fordít, majd:

1. újraindítja a projekt gépét, és megvárja a BASIC készenléti jelét. A
   behelyezett kazetta vagy lemez bent marad, és a host mappa fájljai is
   megmaradnak;
2. beteszi a programot (`inject` vagy `load`, lásd fent);
3. begépeli a `RUN` parancsot.

Ezután a billentyűzet a képernyőé, így azonnal játszhatsz; az Escape
visszaadja a billentyűzetet az IDE-nek. A **Run full screen** az IDE-t is
elrejti. A **Run without reset** (`Ctrl+Shift+R`, vagy Shift+kattintás a
**Run** gombra) kihagyja az újraindítást, és a TVC-t úgy használja, ahogy van;
ez gyorsabb, de feltételezi, hogy a TVC a BASIC készenléti jelénél áll.

Ha a fordítás nem sikerül, a hibák az eszközsor alatt jelennek meg
`fájl:sor: üzenet` alakban. Egyre kattintva az a fájl nyílik meg annál a
sornál.

### Szerkesztés

A mentetlen változások megmaradnak, amíg az rtvc fut, akkor is, ha másik
fájlra váltasz. Ha mentetlen fájlokkal lépsz ki, az rtvc megkérdezi, mentse-e
őket. A TVC által a projektbe mentett fájl megjelenik a fájlválasztóban, és
megnyitva az új tartalmat mutatja.

| Billentyű | Művelet |
| --- | --- |
| `Ctrl+F` | keresés (Enter: következő, Shift+Enter: előző; F3 és Shift+F3 ismétli) |
| `Ctrl+G` | ugrás egy sorra |
| `Ctrl+/` | a kijelölt sorok megjegyzésbe tétele vagy visszaállítása |
| Tab, Shift+Tab | a kijelölt sorok behúzása vagy kihúzása |

A `.cas`, `.dsk` és más bináris fájlok hexa listaként nyílnak meg. Egy `.cas`
fájlban lévő BASIC programot a **BASIC listing** gomb szövegként mutat.

## BASIC

A BASIC programok sorszámozott, egyszerű szövegek, ahogy a TVC-n begépelnéd
őket:

```basic
10 PRINT "Hello!"
20 FOR I=1 TO 10
30 PRINT I
40 NEXT I
```

A Build a szöveget a TVC saját tokenizált alakjára fordítja (ugyanazokra a
bájtokra, mint a begépelés és a `SAVE`), így a `LOAD` és a `RUN` a megszokott
módon működik. Az IDE színezi a sorszámokat, a kulcsszavakat, a szövegeket és a
megjegyzéseket (`REM` vagy `!`). A magyar ékezetes betűket (`á é í ó ö ő ú ü
ű`) úgy írod, ahogy gépeled őket, és a TVC saját kódjaiként tárolódnak.

- A **...** > **Renumber** egy kezdőszámtól adott lépésközzel újraszámozza a
  sorokat (alapból 10-től 10-esével), és ehhez igazítja a `GOTO`, `GOSUB`,
  `ON ... GOTO`, `THEN`, `ELSE` és `RESTORE` célpontjait. A szöveget módosítja,
  de nem menti, így előbb megnézheted. A nem létező sorokra mutató ugrásokat
  változatlanul hagyja, és az állapotsor megszámolja őket.
- A `Ctrl+/` a sorszámok után `!` megjegyzést tesz.
- A program akkora lehet, amekkora a BASIC memóriájába belefér: 64K-s TVC-n
  42 256 bájt.

A **Help > Help Contents** rövid BASIC-összefoglalót ad az rtvc-n belül; a
parancsokat részletesen a [TVC BASIC referencia](basic.md) sorolja fel. Ha BASIC-ből
szeretnél zenét lejátszani, lásd: [Zene a programban](#zene-a-programban); a
hangeffektekhez a hangszerkesztő **Copy BASIC** gombja `SOUND` sorokat ír.

## Assembly

Az assembly programok az rtvc assemblerének szóló Z80 források. A kezdő
program mutatja a felépítést:

```asm
; Hello: prints a line and returns to BASIC.

        ORG 4000H
START:  LD DE,MESSAGE
        LD BC,MESSAGE_END-MESSAGE
        RST 30H
        DB 22H              ; editor block output: BC bytes from DE
        RET

MESSAGE:
        DB "Hello from Hello!",0DH,0AH
MESSAGE_END:
```

- Az `ORG` adja meg, hol fut a program, `1A3EH` és `BFFFH` között bárhol. A
  Build egy rövid BASIC sort és egy betöltőt tesz a kód elé, így a `main.cas`
  BASIC programként töltődik be és indul, majd a `START` címkére ugrik (ha
  nincs `START`, az első bájtra). Egy `RET` visszatér a BASIC-be.
- Az `ORG` helyett írt `BASIC_START` magát a programot teszi egy BASIC sorrá,
  nagyon kis programokhoz.
- Az `INCLUDE "file.inc"` egy másik fájlt fordít be a helyére, az
  `INCBIN "font.bin"` egy fájl bájtjait teszi be, az `IMPORT` pedig egy másik
  program `.toml` fájljából hozza be a címkéket. Az elérési utak az őket
  megnevező fájlhoz képest értendők; a `..` egy mappával feljebb lép, a `/`
  jellel kezdődő út pedig a gyökérmappából indul, így a projektek közös
  könyvtármappát használhatnak.
- Az `INCGFX`, `INCSFX` és `INCMUS` az IDE szerkesztőiben készült képeket,
  hangeffekteket és dalokat hozza be; lásd a következő fejezeteket.

![A game.asm az INCGFX-szel behozott ship.gfx SHIP sprite-ját rajzolja ki; a Run után a hajó megjelenik a képernyőn](../info/images/assembly.png)

Fordítás után a debugger ismeri a program címkéit: a Debug elrendezésben a
visszafejtett kód minden címkézett cím előtt egy `címke:` sort mutat, és a
töréspontlista nevükön nevezi a címeket. Az egész nyelvet (direktívák,
makrók, kifejezések és a parancssori `rtvc-asm`) az
[assembler referencia](assembler.md) írja le.

A **Help > Help Contents > Assembly** írás közben is kéznél tart egy rövid
összefoglalót: a direktívákat, minden Z80 utasítást a T-ciklusaival, a TVC
memóriatérképét és lapozását, a videómemória felépítését, a portokat, a
billentyűzet sorait és a gyakori `RST 30H` rendszerhívásokat.

## Hangeffektek és zene

A TVC-nek egy hanggenerátora van. Az rtvc háromféleképpen használja:

| Fajta | Fájl | Szerkesztő | Lejátssza |
| --- | --- | --- | --- |
| Hangeffektek | `.sfx` | hangszerkesztő | a BASIC `SOUND` parancsa, vagy assemblyből a ROM (`INCSFX`) |
| Játékzene | `.mus`, Tier 0 motor | zeneszerkesztő | a Tier 0 lejátszó: egy szólam és dobok, elég könnyű ahhoz, hogy egy játék mellett szóljon, és effektek is szólhatnak fölötte |
| Címzene | `.mus`, 3ch_adsr motor | zeneszerkesztő | Szalontai Béla háromszólamú lejátszója: gazdag hang, de a gép idejének nagy részét elveszi |

### A hangszerkesztő (.sfx)

Egy `.sfx` fájlban egy vagy több effekt van. Az effekt lépések sora; minden
lépés egy hang (vagy szünet), egy 0 és 15 közötti hangerő, és egy hossz 20 ms-os
ütemekben (tick). Üres fájlnál a **New sound effect** gomb jelenik meg.

![A hangszerkesztő: a kék oszlopok a lépések hangmagasságát, a zöldek a hangerejét adják](../info/images/sound-editor.png)

A rács minden lépést egy oszloppal mutat a hangmagasságánál, alatta a
hangerővel. A rácson húzva hangokat rajzolsz, jobb gombbal húzva szüneteket,
az alsó oszlopokon húzva pedig a hangerőt állítod. A rács feletti sorban
választható az effekt (hozzáadás, törlés, átnevezés), az alapértelmezett
lépéshossz (**Speed**) és a lépések száma. A lépéssor a kijelölt lépést
szerkeszti.

Billentyűk a rácson: a Szóköz lejátssza, a Bal és Jobb nyíl lépést választ, a
Fel és Le nyíl félhanggal mozgatja a hangját (Shifttel oktávval), a `.`
szünetet tesz, az `I` lépést szúr be, a Delete törli.

- A **Copy BASIC** az effektet lejátszó, 1000-es sorszámtól kezdődő `SOUND`
  sorokat másol a vágólapra, hogy egy BASIC programba illeszd.
- A **Copy for songs** `.mus` hangszerként másolja az effektet, hogy egy
  Tier 0 dal a zene fölött lejátszhassa.
- Assemblyben az `INCSFX "sounds.sfx"` a ROM hangrutinjának szóló táblákként
  hozza be az effekteket; az
  [assembler referencia](assembler.md#fájlok-include-incbin-és-import) egy
  rövid, egyet lejátszó rutint is mutat.

### A zeneszerkesztő (.mus)

Egy új vagy üres `.mus` fájl választással indul:

- **Game music: 1 voice and drums (tier0)**: játékzene, egy szólam és dobok
- **Title music: 3 voices (3ch_adsr)**: címzene, három szólam
- vagy illessz be MML szöveget (`t120 l8 o4 cdeg`, `A`, `B`, `C` sorok a
  csatornákhoz, vagy egy Mabinogi `MML@...;` dal), és nyomd meg az **Import
  MML** gombot; lásd [MML- és MIDI-dalok importálása](#mml--és-midi-dalok-importálása).

A szerkesztő egyszerre egy **szakaszt** (section) mutat zongoratekercsként: az
idő balról jobbra halad, soronként egy oszloppal, a hangmagasság lentről
felfelé nő.

![A zeneszerkesztő lejátszás közben: a narancs vonal a lejátszási jel, a hallott sornál](../info/images/music-editor.png)

- Kattintással a kiválasztott hangszerrel teszel le egy hangot; jobbra húzva
  kitartod; jobb kattintással szünetet teszel.
- A nyilak sorokat választanak és mozgatják a hangot (Shift: oktáv); a `.`
  szünetet tesz, a Delete töröl.
- A **Channel 1 2 3** választja ki a szerkesztett csatornát. A többi csatorna
  halványabban látszik, a motor által nem játszott csatornák még halványabban.
- Tier 0-nál a hangok alatti dobsáv egy sorba beteszi vagy kiveszi a
  kiválasztott **Drum** dobot. A **plays 1 2 3** választja ki, melyik csatorna
  hangjait játssza a Tier 0, így egy háromcsatornás dal szólamonként is
  meghallgatható.
- Egy hang letételekor vagy mozgatásakor az önmagában megszólal, így hallod,
  mit állítottál be.
- Hangnem és skála (dúr, moll, pentaton) választásakor az új hangok ahhoz
  igazodnak.

A rács feletti sorok a dalt állítják:

- A **motor** (engine), a **Speed** (20 ms-os tickek soronként: a kisebb
  gyorsabb) és a **Swing** (minden második sor hossza, egyenetlen lüktetéshez).
- **Section**: szakasz kiválasztása, hozzáadása (**+**), másolása (**Copy**),
  törlése (**−**), átnevezése, és hosszának megadása a **Rows** mezőben.
- **Play order**: a szakaszok lejátszási sorrendje. Egyre kattintva azt
  szerkesztheted; jobb kattintással áthelyezheted, kiveheted, vagy a **Loop
  from here** ponttal kijelölheted, hol folytatódik a lejátszás a végén.
- **Instrument**: az új hangok hangszere; az **Add...** a motorhoz készült
  hangszert ad hozzá, alatta pedig a beállításai vannak. 3ch_adsr-nél a
  hangszernek hossza van (meddig cseng a hang); Tier 0-nál hangerő- és
  hangmagasság-listája, prioritása a dobokhoz és effektekhez, valamint
  csúszása (slide).

Az **Undo** és a **Redo** a munkamenet minden változását megőrzi. Az **Edit as
text** (vagy a **Text** gomb) a `.mus` szöveget mutatja, amely kézzel is
szerkeszthető; a formátumot az
[rtvc referencia (angol)](../info/rtvc.md#music-songs) írja le. A szerkesztő
minden változáskor újraírja a szöveget, ezért a `.mus` fájl megjegyzései nem
maradnak meg. A figyelmeztetések, például a motor által nem játszható hangok,
a vezérlők alatt jelennek meg.

### Lejátszás

A szerkesztő feletti lejátszósor:

| Vezérlő | Mit csinál |
| --- | --- |
| ⏮ | vissza az elejére |
| **Play** | lejátszás a lejátszási jeltől (a szerkesztőben Szóköz) |
| **Play from row** | lejátszás a kijelölt sortól (szövegnézetben **Play from cursor**) |
| **Stop** | megállítja; a lejátszási jel ott marad, ahol a zene megállt (Szóköz is) |
| Ismétlési mód | **Loop song** (a lejátszási sorrend, majd annak ismétlése), **Loop section** (egy szakasz újra és újra), **Play once** (egyszer) |
| **Mute 1 2 3** | a következő lejátszásból kihagyja a csatornákat |
| **In machine** | a szerkesztő helyett a képernyő TVC-jén játssza le |

A dal azonnal szól a szerkesztőben; a képernyő TVC-je közben érintetlen
marad. Egy jel mutatja a hallott sort, és a nézet szakaszról szakaszra követi.
Megállítás után a Play a jeltől folytatja; a rács alatti sorszámokra
kattintva vagy rajtuk húzva mozgathatod.

**Lejátszás közben is szerkeszthetsz.** A módosított hang akkor szólal meg,
amikor a lejátszás legközelebb odaér, a módosított hangerő- vagy
hangmagasság-lista a következő ticknél. A nagyobb változások, például ha egy
kitartott hangból új hang lesz, vagy egy szakasz hosszabb lesz, a hallott
sortól újraindítják a lejátszást, így az épp szóló hangok egyszer újra
megszólalnak.

A szerkesztő ugyanazt a lejátszókódot használja, mint a TVC, így azt hallod,
amit a program játszani fog. Az **In machine** ezt be is bizonyítja: egy kis
programot fordít, és a képernyő TVC-jén futtatja.

Tier 0 dal lejátszása közben a lejátszósor a dal hangszereit is felsorolja, és
a **Play effect** egyet hangeffektként szólaltat meg a zene fölött, ahogy egy
játék tenné.

### MML- és MIDI-dalok importálása

Nem kell üres rácsról indulnod. Az **MML** (Music Macro Language) a zene
rövid szöveges formája, és rengeteg van belőle az interneten. Illeszd be egy
üres `.mus` fájl kezdőképernyőjén, és nyomd meg az **Import MML** gombot:

```text
#TITLE Tune
t120 l8 o4            ; tempó, alapértelmezett hanghossz, oktáv
A cdeg >c4< r g&g     ; A csatorna: hangok, egy negyed, egy szünet, egy kötés
B o2 c2 g2            ; B csatorna
A [cdeg]3             ; a [ ... ]3 háromszor ismétel
```

A hangok `c`-től `b`-ig írhatók, `+` (kereszt) vagy `-` (bé) jellel és
hosszal (4 negyed, 8 nyolcad, a pont nyújt); az `r` szünet, az `o`, `<` és `>`
az oktávot, az `l` az alapértelmezett hosszt, a `t` a tempót állítja. Az `A`,
`B` és `C` sorok a három csatorna. A `MML@` kezdetű, a csatornákat vesszővel
elválasztó Mabinogi-dalok úgy illeszthetők be, ahogy vannak. Egy csatornából
Tier 0 dal lesz, kettőből vagy háromból 3ch_adsr dal.

Mire számíts:

- A hangok tizenhatodos rácsra kerülnek, a tempó adja a dal sebességét. A
  nagyon rövid hangok (fél sornál rövidebbek) kimaradnak.
- Egy csatorna egyszerre egy hangot játszik, ezért az akkordokból a legfelső
  hang marad.
- A hangerő (`v`) és a hangkitartás (`q`) nem számít; a dal alapértelmezett
  hangszereket kap, amelyeket utána lecserélhetsz.
- A dal 64 soros szakaszokra oszlik, és egy ismétlődő rész újra lejátszott
  szakasz lesz.

A **MIDI fájlokat** (`.mid`) parancssorból lehet importálni:

```bash
rtvc-mus --import tune.mid -o tune.mus
```

Kilistázza a fájl sávjait, és legfeljebb hármat vesz át; a `--tracks 2,1,3`
választja ki, melyeket, csatornasorrendben. A dobokat nem importálja. Másold a
`.mus` fájlt a fájlkezelővel egy projektbe, és a zeneszerkesztőben nyílik meg.

Nagy Mabinogi MML-gyűjtemény, sok játék- és filmzenével:
[gunesmml.weebly.com](https://gunesmml.weebly.com/gunes-favorites.html). Ezek
a feldolgozások és a bennük lévő zene a szerzőiké: tanuláshoz és a szerkesztő
kipróbálásához használd őket, és mielőtt egy ilyet tartalmazó programot
megosztasz, nézz utána, szabad-e.

### Zene a programban

- **BASIC-ből:** a zeneszerkesztő **Copy BASIC** gombja egy BASIC
  sortömböt másol: a program elejére egy betöltőt, a dalt pedig 9000-től
  `DATA` sorokként. Ezután az `EXT 0` elindítja a zenét, az `EXT 1`
  megállítja, az `EXT 3,N` pedig az `N`. hangszert effektként szólaltatja meg.
  A Tier 0 dal a BASIC program futása közben szól; a 3ch_adsr dal
  billentyűnyomásig szól.
- **Assemblyből:** az `INCMUS "tune.mus"` behozza a dalt, a lejátszók pedig be
  vannak építve az assemblerbe:

  ```asm
          INCLUDE "tvcmus0.inc"   ; a Tier 0 lejátszó
  START:  LD HL,TUNE
          CALL MUS0_START         ; az 50 Hz-es megszakításon szól
          ...
          LD HL,TUNE_I_BANG
          CALL MUS0_SFX           ; effekt a zene fölött
          ...
          CALL MUS0_STOP
          INCMUS "tune.mus"
  ```

  A 3ch_adsr változatot az
  [assembler referencia](assembler.md#fájlok-include-incbin-és-import)
  mutatja.

A 3ch_adsr lejátszó Szalontai Béla (Fast & Force) munkája, MIT licenc alatt:
ha 3ch_adsr zenét játszó programot osztasz meg, tüntesd fel őt, ahogy a
[tvc3ch_adsr.inc](../coding/lib/tvc3ch_adsr.inc) licencszövege kéri. A mások
által készített MML- vagy MIDI-fájlokból átalakított zene az ő munkájuk marad; mielőtt egy ilyet tartalmazó programot megosztasz, nézd meg a
felhasználási feltételeit.

## Grafika

Egy `.gfx` fájl egy videómódhoz tartalmaz sprite-okat: 2, 4 vagy 16 színhez. A
képszerkesztőben nyílik meg; üres fájlnál új 2, 4 vagy 16 színű képet kínál
egyetlen 16x16-os sprite-tal, vagy a **From the TVC screen** pontot (a TVC
képernyőjéről).

![A képszerkesztő a 16x16-os, 4 színű SHIP sprite-tal](../info/images/image-editor.png)

- **Sprite-ok:** a felül lévő választó választ sprite-ot; a **+** újat ad
  hozzá, a **−** törli, a mezőkben pedig átnevezheted, és megadhatod a
  szélességét és magasságát. A szélesség egész bájtokban nő: 2 színű módban 8,
  4 színűben 4, 16 színűben 2 képponttal.
- **Mód:** váltáskor a szélességet egész bájtra kerekíti felfelé, és a
  képpontokat az új mód színeire korlátozza.
- **Eszközök:** Pen (P, toll), Line (L, vonal), Rect (R, téglalap), Fill (F,
  kitöltés), Pick (I, színfelvétel) és Select (S, kijelölés). A bal gomb a
  választott színnel rajzol, a jobb a 0-s színnel. Rács jelöl minden
  képpontot, bájthatáronként erősebb vonallal.
- **Színek:** egy színmintára kattintva azzal rajzolsz. 2 és 4 színű módban
  egy színmintára jobb gombbal kattintva választhatod ki, a TVC 16 színe közül
  melyiket mutassa.
- **Nagyítás:** `Ctrl` és egérgörgő.
- **Undo** és **Redo** (visszavonás, újra): `Ctrl+Z` és `Ctrl+Shift+Z`.

A képpontok olyan szélesek, ahogy a TVC mutatja őket: 16 színű módban kétszer
olyan szélesek, mint magasak, 4 színűben négyzetesek, 2 színűben fele olyan
szélesek.

A **Select** egy keretet húz. A kereten belül húzva mozgatod a képpontokat; a
nyilak egy képponttal tolják (Shifttel egy bájttal vagy 8 sorral). A Delete
törli, az Escape vagy egy kívül eső kattintás elengedi, a `Ctrl+A` az egész
sprite-ot kijelöli. A másolás, kivágás és beillesztés a vágólapot használja,
`.gfx` szövegként, így a szövegnézetből vagy egy másik szerkesztőből is
beilleszthetsz sorokat. A **Crop** a kijelölésre vágja a sprite-ot, a **New
sprite** pedig új sprite-ot készít belőle.

A **Grab screen** új sprite-ként, `SCREEN` néven adja hozzá azt, amit a TVC a
képernyőn mutat, a képernyő módjában és palettájával: rajzolj valamit
BASIC-ben, kapd el, és itt szerkeszd tovább.

A **Text** gomb szövegként mutatja a fájlt:

```text
; ship.gfx
mode 4                      ; 2, 4 vagy 16 szín
palette SHIP_PAL 0 12 10 9  ; elhagyható: színszámok névvel ellátott palettája
sprite SHIP 8x2             ; név és méret képpontban
..1111..
.322221.
```

Minden képpont `.` (0-s szín) vagy egy hexadecimális számjegy. Assemblyben az
`INCGFX "ship.gfx"` minden sprite-ot azokként a bájtokként ad ki, amelyeket a
videóhardver olvas, a `SHIP_W`, `SHIP_H` (képpont) és `SHIP_BW` (bájt
soronként) értékekkel együtt, így egy program a képernyőre másolhatja. A
névvel ellátott palettából a palettaportok négy értéke lesz. A szerkesztő
minden változáskor újraírja a szöveget, ezért a megjegyzések nem maradnak meg.

## Billentyűparancsok

macOS alatt Ctrl helyett Cmd, kivéve a fenti nézetváltó billentyűket, amelyek
mindenhol Ctrl-lal mennek.

| Billentyű | Hol | Művelet |
| --- | --- | --- |
| `Ctrl+1` … `Ctrl+4` (böngészőben: `Ctrl+Shift+1` … `4`) | bárhol | játéknézet, debugger, IDE, fájlkezelő |
| ``Ctrl+` `` | bárhol | Developer view be vagy ki (böngészőben lapot válthat) |
| `Ctrl+S` | szerkesztő | mentés |
| `Ctrl+R` (böngészőben: `Ctrl+Enter`) | szerkesztő | Run |
| `Ctrl+Shift+R` | szerkesztő | Run újraindítás nélkül |
| `Ctrl+B` | szerkesztő | Build |
| `Ctrl+F`, F3, Shift+F3 | szerkesztő | keresés, következő, előző |
| `Ctrl+G` | szerkesztő | ugrás sorra |
| `Ctrl+/` | szerkesztő | sorok megjegyzésbe tétele vagy visszaállítása |
| Escape | képernyő | a billentyűzet visszaadása |
| Szóköz | zene- és hangszerkesztő | lejátszás és megállítás |
| `Ctrl+Z`, `Ctrl+Shift+Z` | kép-, hang- és zeneszerkesztő | visszavonás, újra |
| F3, F5, F6, F7, F8, Tab | fájlkezelő | megtekintés, másolás, áthelyezés, mappa, törlés, panelváltás |
