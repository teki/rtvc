# TVC műszaki referencia

A Videoton TV Computer hardverének leírása emulátorszerzőknek és alacsony
szintű programok fejlesztőinek.

Ez a TVC megvalósítástól független leírása. Ismerteti a memória- és
I/O-térképet, az időzítési összefüggéseket, a megszakítások bekötését, a
videóadatok útját, a billentyűzetmátrixot, a hang- és kazettahardvert, valamint
a bővítőeszközöket. Nem ismétli meg a Z80, az MC6845 és az FD1793 általános
leírását; ahol a TVC bekötése nem változtat a viselkedésükön, ott az eredeti
alkatrész-dokumentáció az irányadó.

Azt, hogy ez a projekt hogyan modellezi a gépet (megjelenítők, snapshotok,
hibakereső felületek, kezelőfelület, fordítási célok), az
[rtvc implementációs referencia (angol)](../info/rtvc.md) írja le.

[![A TVC blokkvázlata](../info/tvc-block-diagram.svg)](https://raw.githubusercontent.com/teki/rtvc/refs/heads/master/info/tvc-block-diagram.svg)

A [blokkvázlat](https://raw.githubusercontent.com/teki/rtvc/refs/heads/master/info/tvc-block-diagram.svg) a fő egységeket és buszokat
mutatja, a TVC hardverkönyv 1., 3., 7., 11. és 28. ábrája alapján. A CPU egy
közvetlen adatbuszt (D0-D7) hajt meg, és egy 74LS245-ön keresztül egy
pufferelt adatbuszt (BD0-BD7). Az ábrán a lejjebb ismertetett
kurzormegszakítás és az MA9 kioltó tároló is szerepel.

## Tartalom

**Áttekintés**

- [Műszaki adatok](#műszaki-adatok)
- [Gépváltozatok](#gépváltozatok)
- [Órajel és időzítés](#órajel-és-időzítés)
- [Reset állapot](#reset-állapot)

**Hardverprogramozás**

- [CPU- és buszkonvenciók](#cpu--és-buszkonvenciók)
- [Memóriatérkép](#memóriatérkép)
- [I/O-térkép](#io-térkép)
- [Megszakítási rendszer](#megszakítási-rendszer)
- [Videórendszer](#videórendszer)
- [Billentyűzet](#billentyűzet)
- [Hang és időzítő](#hang-és-időzítő)
- [Kazettaillesztő](#kazettaillesztő)
- [Nyomtatóillesztő](#nyomtatóillesztő)
- [Bővítőrendszer](#bővítőrendszer)
- [HBF floppyillesztő](#hbf-floppyillesztő)
- [Csatlakozók](#csatlakozók)

**Média és firmware**

- [A CAS kazettaformátum](#a-cas-kazettaformátum)
- [Nyers DSK lemezképek](#nyers-dsk-lemezképek)
- [A rendszer-ROM elhelyezése](#a-rendszer-rom-elhelyezése)
- [Firmware](#firmware)

**Megvalósítási megjegyzések**

- [Minimális emulátormodell](#minimális-emulátormodell)
- [Pontosságra érzékeny viselkedés](#pontosságra-érzékeny-viselkedés)
- [Külső alkatrész-hivatkozások](#külső-alkatrész-hivatkozások)

---

## Műszaki adatok

| Jellemző | A TVC értéke |
| --- | --- |
| CPU | Zilog Z80-kompatibilis CPU |
| CPU-órajel | 3 125 000 Hz |
| CPU T-állapot | 320 ns |
| CPU-címtartomány | 64 KiB, négy 16 KiB-os lapozási ablakra osztva |
| CPU I/O-tartomány | a TVC eszközei az alsó 8 bites portcímet használják |
| Alap RAM | 32 KiB (U0-U1) a 32K, 64 KiB (U0-U3) a 64K és 64K+ gépen |
| Videó-RAM | egy 16 KiB-os bank az alapgépeken, négy bank a TVC 64K+ gépen |
| Rendszer-ROM | 16 KiB SYS bank és 8 KiB EXTH; a kezelési útmutató szerint 20 KiB van beépítve, legfeljebb 24 KiB lehet |
| Programmodul-ROM ablaka | 16 KiB CART bank |
| Bővítő ROM | 8 KiB EXTH bank az EXT leképezés felső felében |
| Videóvezérlő | MC6845-kompatibilis CRTC, időzítés- és címgenerátorként |
| CRTC-karakterórajel | 1 562 500 Hz, pontosan két CPU T-állapotonként egy |
| Szokásos soridő | 64 µs, 200 CPU T-állapot (15 625 Hz) |
| Szokásos képkocka | 314 sor, 62 800 CPU T-állapot, 20,096 ms (49,76 Hz) |
| Szokásos aktív kép | 512 x 240 forrásképpont |
| A TVC színei | 16 szín: fényesség, zöld, vörös, kék bitek |
| Hang | egy programozható osztó/számláló csatorna és 4 bites amplitúdó/DAC |
| Billentyűzet | 10 sor x 8 oszlop, aktív alacsony (a 8-9. sor a botkormányoké) |
| Kazetta | két csatlakozó; szoftveresen dekódolt bemenet, szoftveresen billentett kimenet, két motorkimenet |
| Nyomtató | Centronics típusú 8 bites párhuzamos kimenet strobe és nyugtázó jellel |
| Bővítés | négy I/O-hely és egy kiválasztott 8 KiB-os memóriaablak |
| Videókimenetek | UHF RF (PAL), kompozit videó, RGB kompozit szinkronnal |
| CPU megszakítási mód | IM 1 (`RST 38H`), a firmware állítja be |

A CPU felől nézve a Z80 és az MC6845 közönséges alkatrész. A TVC-re jellemző
viselkedés a memórialapozóban, a portdekódolásban, a CRTC és a VRAM közötti
címbekötésben, a képpontok sorosításában, a palettában és a megszakítások
bekötésében van.

## Gépváltozatok

A TVC három változatban készült, mindegyik saját alaplappal:

| Változat | Alaplap | Felhasználói RAM | 0. lap, `11b` választás | Videó-RAM |
| --- | --- | --- | --- | --- |
| TVC 32K | HBA | U0-U1 az alaplapon; U2-U3 csak RAM-bővítővel | U3 (a bővítőn) | egy 16 KiB-os bank, VID0 |
| TVC 64K | HBA-1 | U0-U3 | U0, hacsak az alaplapot át nem alakították | egy 16 KiB-os bank, VID0 |
| TVC 64K+ | HBA-2 | U0-U3 | U3 | négy 16 KiB-os bank, VID0-VID3 |

A 32K és a 64K csak a felhasználói RAM méretében tér el, ezért a 32K gép
RAM-bővítővel 64K gépként viselkedik. A lapozó áramkör ehhez az U2 és az U3
kiválasztójelét (`NP2`, `NP3`) kivezeti a bővítőcsatlakozóra. Bővítő nélküli
32K gépen az U2-t vagy U3-at kiválasztó lapok mögött nincs memória.

Az alaplapok további eltérései:

- A lapozóregiszter a 32K és a 64K gépen 5 bites, a 64K+ gépen 6 bites. A
  2. bit (videómemória az 1. lapon) csak a 64K+ gépen létezik; máshol az 1. lap
  mindig U1.
- A 32K és a 64K alaplapon van utasításlehívási `/WAIT` áramkör (lásd
  [Várakozás utasításlehíváskor a 32K és 64K alaplapon](#várakozás-utasításlehíváskor-a-32k-és-64k-alaplapon)).
  A 64K+ alaplapon nincs; a `/WAIT` jelet egy kártya itt is meghajthatja.
- A 32K és a 64K gépen a programmodul ROM-ja a közvetlen adatbuszra
  kapcsolódik, a 64K+ gépen a puffereltre.
- A 64K+ a busz átadását nyugtázó jelet kivezeti a bővítőcsatlakozóra.

A ROM-változatok, például a BASIC 1.2 és 2.2, a firmware-t cserélik le, nem az
itt leírt buszfelépítést. A VT-DOS rendszer egy HBF bővítőkártyával és
DOS ROM-mal egészíti ki az alapgépet, magát a gépet nem változtatja meg.

## Órajel és időzítés

Emulációhoz a 3,125 MHz-es CPU-órajel a praktikus közös időalap:

```text
CPU T-állapot        1 / 3 125 000 s = 320 ns
CRTC-karakterórajel  1 562 500 Hz    = 2 CPU T-állapot
szokásos képsor      64 us            = 200 CPU T-állapot
szokásos képkocka    314 sor          = 62 800 CPU T-állapot
                     20,096 ms        = 49,76 Hz
```

Mindhárom változat egyetlen 25 MHz-es oszcillátorból állítja elő az órajeleit,
köztük a 6,25 MHz-es `6M25` és a 3,125 MHz-es `3M125` CPU-órajelet. Mindkettő a
bővítőcsatlakozón is megjelenik.

A firmware szokásos CRTC-beállításával egy sor 100 karakterórajelből áll. Egy
karakterórajel alatt az áramkör egy bájtot olvas ki, és nyolc kimeneti
képpontidőre sorosítja. A szokásos aktív terület 64 karakter széles és 60
karaktersor magas, soronként négy rasztersorral: 512 x 240 forrásképpont.

A képkocka hossza a firmware CRTC-értékeiből adódik: 78 darab 4 soros
karaktersor és 2 kiegészítő sor, összesen 314 sor. Ezt a kezelési útmutató is
megerősíti: 15 625 Hz, 314 sor/kép, 49,76 Hz. A CRTC-t a program
átprogramozhatja, ezért a képidőzítést a CRTC állapotából kell származtatni,
nem ezekből az alapértékekből.

## Reset állapot

Hardveres resetkor:

- a Z80 a szokásos reset állapotából indul: `PC=0`, tiltott megszakítások,
  0-s megszakítási mód, `I=R=0`;
- a fő lapozóregiszter értéke gyakorlatilag `0x00`;
- a videólapozó regiszter `0x00`-ra törlődik;
- a keretregiszter feketére törlődik;
- a nyomtató adatregisztere `0x00`-ra törlődik, a nyomtató készenléti tárolója
  (7. állapotbit) pedig 1 lesz;
- a 0. lapon a SYS ROM van;
- az 1. lapon az U1 RAM;
- a 2. lapon a VID0;
- a 3. lapon a CART ROM;
- a kiválasztott bővítőmemória-hely a 0.;
- a várakozó megszakítási bemenetek inaktívak;
- a hardverkönyv nem ad meg reset utáni értéket a hang-, kazettamotor-,
  billentyűsor-, paletta- és videomód-regiszterekre; az MC6845-nek nincs a
  regisztereit törlő resetbemenete.

A firmware induláskor állítja be a CRTC-t, a palettát, a lapozást, a
megszakítási módot (IM 1) és a megszakítások időzítését. A RAM bekapcsolás
utáni tartalma nincs meghatározva, program nem építhet rá.

A RESET gomb csak a resetvonalat húzza le, a RAM-ot nem törli. A BASIC firmware
az egyszeri megnyomást melegindításnak veszi, amely megtartja a programot; a két
gyors egymás utáni megnyomás hidegindítás, amely törli (kezelési útmutató,
1.4. fejezet). A firmware resetkor beolvassa a színkikapcsoló állását is
(6. állapotbit), és ennek alapján választja ki az alapszíneket.

## CPU- és buszkonvenciók

### A Z80 használata

A TVC nem változtat a Z80 utasításkészletén. A CPU-emulátornak a Z80 szokásos
megszakítás-, HALT-, frissítés- és I/O-viselkedését kell megvalósítania. Ez a
leírás csak a memórián és az I/O-n keresztül látható eszközökkel foglalkozik.

Az alapgép csak a maszkolható `/INT` jelet használja; az `/NMI` jelet csak
bővítőkártya hajthatja meg. A firmware 1-es megszakítási módban fut, így minden
maszkolható megszakítás a `0x0038` címet hívja, és a kezelő a `0x59`
állapotportról olvassa ki a forrást (hardverkönyv, 2.2.4. fejezet). A
megszakítás-nyugtázó ciklus alatt az alaplapon semmi sem hajtja meg az
adatbuszt, ezért az IM 2-re váltó program nem számíthat meghatározott
vektorbájtra.

### Az I/O-ciklus időzítése

Az eszközök a porthozzáférést az I/O gépi ciklus alatt látják, nem az utasítás
végén. A Z80 I/O-ciklusa az utasításkód és az operandus ciklusai után
kezdődik (T7 az `OUT (n),A` és `IN A,(n)`, T8 az `IN r,(C)` és
`OUT (C),r`, T9 az `INI` típusú és T12 az `OUTI` típusú utasításoknál;
indexprefixenként további négy T-állapot). Az eszköz körülbelül három
T-állapottal a ciklus kezdete után tárolja el vagy hajtja meg az adatot: az
I/O-ciklus T1, T2, egy automatikus TW várakozó állapot és T3. A Zilog kézikönyv
ciklusfelsorolása az `INI`/`INIR` utasításnál (4, 5, 3, 4) ellentmond a saját
leírásának; a portolvasás van előbb, tehát (4, 5, 4, 3), amit a FUSE
tesztvektorai is megerősítenek. A keret-, paletta- vagy hangidőzítő-hozzáférés
ezért egy 11-16 T-állapotos utasításon belül a 10-15. T-állapotnál hat, ami
raszteridőzített effektusoknál öt-hét karakternyi eltolódás.

### A videó-RAM várakozó állapotai

A videó-RAM-on a CPU és a CRTC időosztásban osztozik. A DEB jel (CCLK, a
karakterórajel) minden 640 ns-os karakterórajel első 320 ns-át a CPU-nak, a
másodikat a CRTC-nek adja; a megcímzett bájt minden hozzáférési ciklusnál a
saját félperiódusa végén kerül egy közös kimeneti regiszterbe. A
videóbankot címző CPU-ciklusnak ezért egy olyan CPU-félperiódus vége után kell
kiolvasnia a regisztert, amelyben már ki tudta tenni a címet, de még azelőtt,
hogy a következő CRTC-félperiódus felülírja.

A TVC ehhez nem a Z80 `/WAIT` bemenetét használja, mert az csak egész
T-állapotokat tud beszúrni. Helyette egy órajelnyújtó (CLOCK STRECH) áramkör
egy-négy 160 ns-os fél T-állapotra megállítja a CPU órajelét:

- memóriaolvasásnál és -írásnál a T3 magas fázisa addig tart, amíg a T3 lefutó
  éle, ahol a Z80 az olvasott adatot mintavételezi, egy DEB 1-0 átmenet után
  nem következik;
- utasításlehívásnál (M1) a T2 alacsony fázisa addig tart, amíg a T3 felfutó
  éle, ahol a Z80 az utasításkódot mintavételezi, egy DEB 1-0 átmenet után nem
  következik. Az M1 útnak fél órajellel kisebb előkészítési idő elég.

A nyújtás csak attól függ, hogy a ciklus T1 állapota hová esik a DEB-hez képest.
Ha a T1 a DEB felfutása után 0, 1, 2 vagy 3 fél T-állapottal kezdődik:

| T1 eltolása a DEB felfutásától | 0 | 1 | 2 | 3 |
| --- | --- | --- | --- | --- |
| memóriaolvasás vagy -írás nyújtása | 2 | 1 | 4 | 3 |
| utasításlehívás nyújtása | 3 | 2 | 1 | 4 |

A CPU-órajelet fél T-állapotokban számolva (`h`, a memóriaciklus T1
állapotánál, ahol a DEB lefutásánál, azaz a karakterórajel határán
`h mod 4 == 0`):

```text
memóriaolvasás vagy -írás   4 - (h & 3)        fél T-állapot
utasításlehívás (M1)        4 - ((h + 3) & 3)  fél T-állapot
```

Minden videó-RAM-hozzáférés fél és két T-állapot közötti többletbe kerül, a
videó-RAM-ból futó kód pedig `NOP`-onként hat T-állapotra áll be. A többi
memória- és I/O-ciklus nem nyúlik meg. Forrás: Benedek–Monok, *TV-Computer
hardver* (1988; [books/tvchardver](../books/tvchardver/tvchardver.md)),
2.2.4. fejezet és 18–22. ábra (az órajelnyújtó áramkör és idődiagramjai);
az ep128emu ugyanezt a szabályt valósítja meg.

### Várakozás utasításlehíváskor a 32K és 64K alaplapon

A HBA és a HBA-1 alaplapon (32K és 64K gépek) valódi `/WAIT` áramkör is van.
Egy flip-flop minden M1 ciklusban egy CPU-órajelre élesedik, és a `/WAIT` csak
akkor lesz aktív (egy teljes várakozó állapot), ha ugyanekkor egy lassú forrás
kéri: a programmodul (`FAST`), egy bővítőkártya (`NSLOWEXP`), vagy a
rendszer-ROM, ha az alaplapon a TB1 (16 KiB-os rész) vagy a TB9 (8 KiB-os
bővítés) átkötés be van ültetve. A HBA-2 (64K+) alaplapon nincs ilyen áramkör.
A leszállított gépek átkötéseiről itt nincs adat, ezért a ROM szokásos futására
gyakorolt hatás nem ismert.

### Portdekódolás

A TVC perifériáinak leírása 8 bites portszámot használ. Ha a Z80-megvalósítás
a teljes 16 bites I/O-címet adja, az eszközöket az alsó bájt alapján kell
kiválasztani, hacsak egy bővítőkártya leírása nem ír elő további dekódolást.

Az alaplap I/O-dekódere elsődlegesen az A4-A7 vonalakat használja, és csak
akkor engedélyezett, ha A7 0, az `/IORQ` alacsony és az `/M1` magas. A
megszakítás-nyugtázó ciklus (`/IORQ` és `/M1` egyaránt alacsony) ezért egyetlen
eszközt sem választ ki. A `0x80-0xFF` portok az alaplapon semmit sem
választanak ki; a hardverkönyv a `0x80-0x9F` tartományt a videójáték-modulnak
tartja fenn, a `0xA0-0xFF` tartományt pedig szabadon hagyja. A 16 portos
csoportok közül csak a 0. és az 5. csoportot dekódolja tovább az A0-A3, az
olvasás és az írás. A többi eszköz az egész csoportot látja, és csak a neki
szükséges címvonalakat használja; ebből adódnak az [I/O-térkép](#io-térkép)
tükrözései.

A hardverkönyv nem mondja meg, mit ad vissza egy csak írható vagy nem használt
port olvasása.

### Bájtsorrend

A Z80 little-endian. Az `A` címen lévő 16 bites szó alsó bájtja az `A`, a felső
az `A+1` címen van.

## Memóriatérkép

### A CPU lapozási ablakai

A 64 KiB-os CPU-címtartomány négy rögzített 16 KiB-os ablakra oszlik:

| Lap | CPU-tartomány | A fő lapozás vezérlése |
| --- | --- | --- |
| 0 | `0x0000-0x3FFF` | 3-4. bit |
| 1 | `0x4000-0x7FFF` | 2. bit, valamint a videótérkép 0-1. bitje |
| 2 | `0x8000-0xBFFF` | 5. bit, valamint a videótérkép 2-3. bitje |
| 3 | `0xC000-0xFFFF` | 6-7. bit |

A `0x02` port a fő lapozóregiszter. Legyen az értéke `M`.

### Fő lapozóregiszter, `0x02` port

| CPU-ablak | Választás | Leképezés |
| --- | --- | --- |
| 0. lap | `M & 0x18 == 0x00` | SYS ROM |
| 0. lap | `M & 0x18 == 0x08` | CART ROM |
| 0. lap | `M & 0x18 == 0x10` | U0 RAM |
| 0. lap | `M & 0x18 == 0x18` | U3 a 64K+ gépen, U0 az alap TVC-n |
| 1. lap | `M & 0x04 == 0x00` | U1 RAM |
| 1. lap | `M & 0x04 == 0x04` | a kiválasztott videó-RAM a 64K+ gépen; egyébként U1 |
| 2. lap | `M & 0x20 == 0x00` | a kiválasztott videó-RAM; az alap TVC-n VID0 |
| 2. lap | `M & 0x20 == 0x20` | U2 RAM |
| 3. lap | `M & 0xC0 == 0x00` | CART ROM |
| 3. lap | `M & 0xC0 == 0x40` | SYS ROM |
| 3. lap | `M & 0xC0 == 0x80` | U3 RAM |
| 3. lap | `M & 0xC0 == 0xC0` | osztott EXT/EXTH leképezés |

A ROM írásának nincs hatása. A RAM és a videó-RAM írható és olvasható.

### Osztott EXT/EXTH leképezés

Ha a 3. lap az EXT-et választja ki:

```text
0xC000-0xDFFF  a kiválasztott bővítőkártya memóriaablaka, 8 KiB
0xE000-0xFFFF  EXTH ROM, 8 KiB
```

Az alsó 8 KiB-os ablakban aktív kártyát a `0x03` port 6-7. bitje választja ki.
Hiányzó kártya olvasása rendszerint `0xFF`-et ad, az írás hatástalan.

### Videólapozó regiszter, `0x0C-0x0F` portok

A négy port egymás tükre. Legyen a beírt érték `V`. A regiszter csak a TVC 64K+
gépen hat.

| Felhasználás | Bitek | Választás |
| --- | --- | --- |
| Az 1. lapra kerülő videó-RAM | `V & 0x03` | `0`: VID0, `1`: VID1, `2`: VID2, `3`: VID3 |
| A 2. lapra kerülő videó-RAM | `(V >> 2) & 0x03` | `0`: VID0, `1`: VID1, `2`: VID2, `3`: VID3 |
| A videóáramkör által megjelenített videó-RAM | `(V >> 4) & 0x03` | `0`: VID0, `1`: VID1, `2`: VID2, `3`: VID3 |

A CPU által látott és a megjelenített videómemória egymástól függetlenül
választható, így az egyik bankba rajzolni lehet, miközben egy másik látszik.

## I/O-térkép

### Összefoglalás

| Port | Olvasás | Írás |
| --- | --- | --- |
| `0x00` | nem meghatározott | keretszín |
| `0x01` | nem meghatározott | nyomtatóadat |
| `0x02` | nem meghatározott | fő memórialapozás |
| `0x03` | nem meghatározott | billentyűsor és bővítőmemória-hely |
| `0x04` | nem meghatározott | a hangosztó 0-7. bitje |
| `0x05` | nem meghatározott | a hangosztó 8-11. bitje, hangvezérlés, kazettamotorok |
| `0x06` | nem meghatározott | videomód, hangamplitúdó, nyomtató-strobe |
| `0x07` | nem meghatározott | a közös kurzor/hang megszakítás törlése |
| `0x08-0x0B` | nem használt | nem használt |
| `0x0C-0x0F` | nem meghatározott | videólapozás a 64K+ gépen |
| `0x10-0x1F` | a 0. hely regiszterei | a 0. hely regiszterei |
| `0x20-0x2F` | az 1. hely regiszterei | az 1. hely regiszterei |
| `0x30-0x3F` | a 2. hely regiszterei | a 2. hely regiszterei |
| `0x40-0x4F` | a 3. hely regiszterei | a 3. hely regiszterei |
| `0x50-0x57` | billenti a kazettakimenetet, a busz értékét adja vissza | billenti a kazettakimenetet |
| `0x58`, `0x5C` | a kiválasztott billentyűsor | a 0. hely megszakításának engedélyezése/törlése (7. bit) |
| `0x59`, `0x5D` | megszakítás- és rendszerállapot | az 1. hely megszakításának engedélyezése/törlése (7. bit) |
| `0x5A`, `0x5E` | a bővítőkártyák típusazonosítói | a 2. hely megszakításának engedélyezése/törlése (7. bit) |
| `0x5B`, `0x5F` | a hangosztó/számláló újraindítása | a 3. hely megszakításának engedélyezése/törlése (7. bit) |
| `0x60-0x6F` | nem meghatározott | 0-3. palettaregiszter, négy portonként tükrözve |
| `0x70-0x7F` | tükrözött CRTC-hozzáférés | tükrözött CRTC-hozzáférés |
| `0x80-0x9F` | a videójáték-modulnak fenntartva | a videójáték-modulnak fenntartva |
| `0xA0-0xFF` | nem használt | nem használt |

A bővítőhelyek megszakításvezérlését a
[Megszakítások és azonosítás](#megszakítások-és-azonosítás) rész írja le. Ezen
írások többi bitjének szerepe nincs feltérképezve; ismeretlenként kell kezelni
őket.

### A `0x03` port

```text
0-3. bit  a billentyűzetmátrix sora, 0-9
4-5. bit  nem használt
6-7. bit  az EXT memóriaablakhoz kiválasztott bővítőkártya
```

A bővítők I/O-tartománya helyenként rögzített, a 6-7. bit nem befolyásolja.

### A `0x06` port

A `0x06` porton három funkció osztozik. Amikor a program az egyiket írja, a
többi bitjeit meg kell tartania.

```text
7. bit     nyomtató-strobe: a 0 alacsonyra húzza az NDSTRB jelet (lásd Nyomtatóillesztő)
6. bit     nem használt
2-5. bit   hangamplitúdó
0-1. bit   videomód
```

A `0x05` port ugyanígy közös: az osztó 8-11. bitje, a hang és az időzítő
engedélyezése, valamint a két kazettamotor van rajta (lásd
[Hang és időzítő](#hang-és-időzítő) és [Kazettaillesztő](#kazettaillesztő)).

### A `0x59` és `0x5D` állapotport

```text
7. bit   a nyomtató kész (SB7): 1, ha tud bájtot fogadni
6. bit   színkikapcsoló
5. bit   a kazettabemenet szintje (ECIN)
4. bit   közös kurzor/hang megszakítás, aktív alacsony
0-3. bit a bővítőhelyek megszakítási bemenetei, aktív alacsony
```

A két cím egymás tükre.

A 6. bit a házon lévő színkikapcsoló nyomókapcsoló állását adja. Benyomva
eltávolítja a PAL színsegédvivőt a fekete-fehér készülékek kedvéért, a firmware
pedig resetkor szürkében is megkülönböztethető alapszíneket választ; a BASIC
`GRAPHICS` utasítása is figyelembe veszi. A hardverkönyv nem mondja meg, melyik
szint jelenti a benyomott állást.

### Bővítőkártyák azonosítása, `0x5A` és `0x5E`

Az állapotbájt helyenként kétbites kártyatípust tartalmaz:

```text
1-0. bit  0. hely
3-2. bit  1. hely
5-4. bit  2. hely
7-6. bit  3. hely
```

Az azonosítóvonalak magán a kártyán vannak bekötve:

| Bitek | Kártyafajta | OS-név |
| --- | --- | --- |
| `00` | soros (RS232) | `RS232` |
| `01` | videójáték-modul | `VGB` |
| `10` | floppyillesztő | `DISK` |
| `11` | üres hely, vagy `MOPS` ROM-fejléccel azonosított kártya | a fejlécből |

Az üres hely `3` (`11b`) típust jelez, a HBF kártya `2` (`10b`) típust. Lásd:
[Hogyan ismeri fel az operációs rendszer a kártyákat](#hogyan-ismeri-fel-az-operációs-rendszer-a-kártyákat).

## Megszakítási rendszer

A `0x59`/`0x5D` port állapotbitjei aktív alacsonyak:

| Bit | Forrás |
| --- | --- |
| 0 | 0. bővítőhely |
| 1 | 1. bővítőhely |
| 2 | 2. bővítőhely |
| 3 | 3. bővítőhely |
| 4 | közös CRTC-kurzor vagy hangidőzítő |

A CRTC kurzorkimenete és a hangidőzítő a 4. biten és a CPU megszakítási
bemenetén osztozik. A programnak a saját eszközállapotából és időzítéséből kell
megállapítania a forrást. A kérést a kurzorimpulzus, illetve az engedélyezett
hangszámláló 3. bitjének lefutó éle tárolja el: az egy karakter széles kurzor
tehát egy karakterórajellel a kurzorkarakter után kér megszakítást, nem a kurzor
kezdetén. A CURSOR az R10-től R11-ig tartó minden rasztersoron magas a
kurzorkarakternél, ezért az egynél több rasztersor magas kurzor soronként
egyszer kér megszakítást. A Dust Off épít erre: R10=2 és R11=3 mellett a
rasztermegszakítás-táblája két egymást követő soron vár megszakítást.

A szokásos képkocka-megszakítást nem a CRTC VSYNC kimenete adja. A firmware úgy
állítja be a CRTC kurzorcímét és kurzorsorát, hogy a CURSOR a látható kép
utolsó bájtjánál legyen aktív. Ez az impulzus kéri a közös megszakítást,
körülbelül 50 Hz-cel.

A `0x07` portra írt bármilyen érték nyugtázza és törli a 4. bit közös kérését.
A bővítőkártyák nyugtázása kártyánként eltérő.

A CPU mindezeket a forrásokat egyetlen `/INT` vonalon látja, és IM 1-ben fut,
ezért a `0x0038` címen lévő kezelő a `0x59` olvasásával különbözteti meg őket. A
kurzormegszakítást a program a CRTC R10 kurzormód-bitjeivel engedélyezi vagy
tiltja (5-6. bit; a `01` kikapcsolja a kurzort, így a megszakítást is), a
hangmegszakítást pedig a `0x05` port 5. bitjével. A hardverkönyv ezért sorolja
az R10 írását a megszakításkezeléshez.

A kérés a nyugtázásig tárolva marad, tehát nem vész el, amíg a CPU-ban tiltva
van a megszakítás. A CPU a Z80 szokásos engedélyezési szabályai szerint fogadja
el.

## Videórendszer

### Hogyan használja a TVC az MC6845-öt

Az MC6845 adja a karakter- és raszterszámlálókat, a memóriacímeket, a
megjelenítés-engedélyezést (display enable), a szinkronjeleket és a kurzor
időzítését. A TVC képpontformátumait és színeit nem ez határozza meg. A TVC
logikája:

1. a CRTC memória- és rasztercímét 14 bites VRAM-címmé alakítja;
2. kiolvas egy bájtot a megjelenítésre kiválasztott VRAM-bankból;
3. a bájtot a TVC videomódja szerint sorosítja;
4. a képpontértékeket négy palettaregiszteren vagy közvetlen 16 színű biteken
   keresztül színné alakítja;
5. a CRTC CURSOR kimenetét megszakításforrásként használja.

Az MC6845 számlálóinak és regisztereinek általános viselkedése az alkatrész
leírásából vehető. Az alábbiak a TVC-re jellemző bekötést írják le.

### CRTC-portok

A CRTC-hez csak az A0 címvonal jut el, ezért a portpár tükröződik:

```text
0x70, 0x72, ... 0x7E  CRTC-címregiszter
0x71, 0x73, ... 0x7F  a kiválasztott CRTC-adatregiszter
```

A TVC hardverdokumentációja szerint a CPU olvashatja az R12-R13
kezdőcím-regiszterpárt. Az R14-R15 írható és olvasható kurzorcím-regiszter, az
R16-R17 csak olvasható fényceruza-tároló. A csak írható regiszterek olvasása
nyitott busznak megfelelő értéket adjon, például `0xFF`-et. A nagy
címregiszter-értékek nem érvényes regiszterválasztások. Az eredeti MC6845 eltér
ettől a leírástól: az R12-R13 nem olvasható rajta, a nem olvasható
regiszterekre `0x00`-t ad, és a 32-255 választásokat a 0-31-re képezi le. Lásd:
[Az MC6845 változatainak TVC-n fontos eltérései](#az-mc6845-változatainak-tvc-n-fontos-eltérései).

### A firmware szokásos CRTC-beállítása

Az operációs rendszer a `0x70` és `0x71` porton keresztül állítja be az
MC6845-öt. Az alábbi értékek magyarázzák a TVC szokásos képgeometriáját és a
kurzormegszakítás beállítását. Viszonyítási alapnak jók, de nem
megváltoztathatatlan hardverállandók.

| Regiszter | TVC-érték | Jelentése az MC6845-ben | Használata a TVC-n |
| --- | ---: | --- | --- |
| R0 | 99 | teljes sorhossz karakterórajelben, mínusz egy | 100 karakterórajel soronként |
| R1 | 64 | a megjelenített karakterek száma soronként | 64 megjelenített bájt, 512 forrásképpont |
| R2 | 75 | a sorszinkron helye | a TVC vízszintes időzítését a megjelenített területhez igazítja |
| R3 | `0x32` | szinkronszélesség-regiszter | a sorszinkron 2 karakterórajel széles; az MC6845 a felső nibble-t figyelmen kívül hagyja, a VS mindig 16 sor, és a TVC mindkét impulzust külső áramkörrel újraformálja |
| R4 | 77 | teljes képmagasság karaktersorban, mínusz egy | 78 karaktersor képkockánként a függőleges kiegészítés előtt |
| R5 | 2 | függőleges kiegészítés rasztersorban | 2 sorral hosszabb képkocka |
| R6 | 60 | a megjelenített karaktersorok száma | 60 megjelenített karaktersor, 240 aktív képsor |
| R7 | 66 | a képszinkron helye | a képszinkront az aktív kép utánra teszi |
| R8 | 0 | váltottsoros mód, megjelenítés- és kurzorkésleltetés | nem váltottsoros működés; a késleltetés nincs használatban |
| R9 | 3 | a legnagyobb rasztercím egy karaktersoron belül | négy képsor karaktersoronként |
| R10 | 3 | a kurzor kezdő rasztercíme és a kurzormód bitjei | a kurzor a 3. rasztersoron kezdődik; a kurzorkimenet időzítő megszakításforrás |
| R11 | 3 | a kurzor utolsó rasztercíme | azonos az R10-zel, így a kurzorimpulzus egy sor magas |
| R12-R13 | 0 | kezdőcím: az első frissítési memóriacím a függőleges kioltás után | a megjelenítés a TVC videómemóriájának 0. címén kezdődik |
| R14-R15 | `0x0EFF` | kurzorcím: az MA-val összehasonlított frissítési memóriacím | az induló firmware ezzel és az R10/R11-gyel kéri a szokásos képkocka-megszakítást |
| R16-R17 | csak olvasható | fényceruza-címtároló | a bővítőcsatlakozóra van kivezetve; a TVC szokásos firmware-e nem használja |

Ezekből az értékekből `(77 + 1) * (3 + 1) + 2 = 314` képsor adódik.

A szokásos 64 bájtos sorszélességnél az utolsó megjelenített karakter címe:

```text
(60 megjelenített karaktersor * soronként 64 karakter) - 1 = 3839 = 0x0EFF
```

Ezt a CRTC-memóriacímet a kurzorregiszterekre bontva `R14=0x0E` és `R15=0xFF`.
Mivel `R9=3` és `R10=3`, ez a kurzorhely az utolsó megjelenített karaktersor
3. rasztersorán, vagyis az utolsó aktív képsoron kéri a szokásos közös
megszakítást.

Nem minden program tartja meg ezt a kurzorcímet. Egy VT-DOS 1.2 rendszerindítás
után például `R14-R15 = 0x0AFF`, változatlan `R10=3` mellett, így a
kurzormegszakítás a 43. karaktersor 63. oszlopában, a 3. rasztersoron jön. A
VT-DOS lemez-ROM-ja egy DOS-táblából írja be ezt az értéket, amíg átmenetileg a
`0xC000` címre van lapozva, és így lecseréli az induló firmware `0x0EFF`
értékét.

A raszteridőzített kód észreveszi a különbséget. Az a program, amely a
kurzormegszakításból változtatja a keretet vagy a palettát, és a megszakítást az
utolsó aktív képsoron várja, a sima firmware-beállítás után jól működik, de
jóval korábban lép működésbe, ha a VT-DOS már átírta az R14-R15-öt, hacsak a
program maga át nem programozza a CRTC-t. Az aktuális CRTC-állapotot öröklő
játékoknak és átiratoknak vagy el kell viselniük a pillanatnyi kurzorhelyet,
vagy kifejezetten vissza kell állítaniuk a várt kurzorregisztereket.

### A VRAM címbekötése

Legyen:

- `MA` a CRTC memóriacímének alsó 12 bitje;
- `RA` a karaktersoron belüli rasztercím.

A fizikai eltolás egy 16 KiB-os videóbankban:

```text
vram = ((RA & 0x03) << 6)
     |  (MA & 0x003F)
     | ((MA & 0x0FC0) << 2)
```

Másképpen: a VRAM 0-5. bitje az MA0-MA5, a 6-7. bitje az RA0-RA1, a 8-13. bitje
az MA6-MA11 jelet kapja.

A szokásos 64 bájtos sorszélességnél négy egymást követő rasztersor egyetlen
összefüggő 256 bájtos blokkban van:

```text
0. sor, 0. raszter: 0x0000-0x003F eltolás
0. sor, 1. raszter: 0x0040-0x007F eltolás
0. sor, 2. raszter: 0x0080-0x00BF eltolás
0. sor, 3. raszter: 0x00C0-0x00FF eltolás
1. sor, 0. raszter: 0x0100-0x013F eltolás
...
```

A dokumentált szokásos kurzorhelynél `MA=0x0EFF` és `RA=3`, ami a `0x3BFF`
VRAM-eltolást adja: ez az 512 x 240-es kép utolsó bájtja.

### Videomód, `0x06` port, 0-1. bit

| Bitek | Mód | Képpont bájtonként | A szín forrása |
| --- | --- | ---: | --- |
| `00` | 2 színű | 8 | 0-1. palettabejegyzés |
| `01` | 4 színű | 4 | 0-3. palettabejegyzés |
| `10` | 16 színű | 2 | a képpont közvetlenül az IGRB színt tartalmazza |
| `11` | 16 színű | 2 | ugyanaz a sorosítási mód, mint a 2-es módnál |

#### Kétszínű bájt

A bitek a 7. bittől a 0. felé haladva kerülnek ki. A nulla a 0. palettaszínt, az
egy az 1. palettaszínt választja.

#### Négyszínű bájt

Egy képpont két bitje a két nibble között oszlik meg:

```text
0. képpont = (bit3 << 1) | bit7
1. képpont = (bit2 << 1) | bit6
2. képpont = (bit1 << 1) | bit5
3. képpont = (bit0 << 1) | bit4
```

#### Tizenhat színű bájt

A bal képpont a páratlan, a jobb a páros sorszámú biteket használja:

```text
bal  = [bit7 fényesség, bit5 zöld, bit3 vörös, bit1 kék]
jobb = [bit6 fényesség, bit4 zöld, bit2 vörös, bit0 kék]
```

A forrásképpontok vízszintesen ismétlődnek, így minden kiolvasott bájt mindhárom
módban nyolc kimeneti képpontidőt foglal el.

### Paletta és színkódolás

A `0x60-0x63` port tárolja a 0-3. palettabejegyzést. A TVC színértékei:

```text
6. bit  fényesség
4. bit  zöld
2. bit  vörös
0. bit  kék
```

A palettaszíneknél a közbülső bitek nem számítanak. A 4 bites
palettaregiszterekhez csak a BD0, BD2, BD4 és BD6 adatvonal jut el, a
regisztert az A0-A1 választja ki, ezért a `0x60-0x6F` tartományban minden
regiszter négy portonként ismétlődik.

A fényességbit minden világító csatornát skáláz: az RGB kimeneten, 75 ohmos
lezárással, a világító csatorna szintje beállított fényességbittel 1 V,
törölttel 0,6 V; a fekete 0 V. A kezelési útmutató színtáblázata a relatív
szinteket 1-nek és 0,57-nek adja meg, és megadja a fekete-fehér készüléken
látható világosságot (Y) is:

| Szín | Palettabájt | G | R | B | Y |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 fekete | `0x00` | 0 | 0 | 0 | 0 |
| 1 sötétkék | `0x01` | 0 | 0 | 0,57 | 0,06 |
| 2 sötétvörös | `0x04` | 0 | 0,57 | 0 | 0,17 |
| 3 sötét bíbor | `0x05` | 0 | 0,57 | 0,57 | 0,23 |
| 4 sötétzöld | `0x10` | 0,57 | 0 | 0 | 0,34 |
| 5 sötét kékeszöld | `0x11` | 0,57 | 0 | 0,57 | 0,40 |
| 6 sötétsárga | `0x14` | 0,57 | 0,57 | 0 | 0,51 |
| 7 szürke | `0x15` | 0,57 | 0,57 | 0,57 | 0,57 |
| 8 fekete | `0x40` | 0 | 0 | 0 | 0 |
| 9 kék | `0x41` | 0 | 0 | 1 | 0,11 |
| 10 vörös | `0x44` | 0 | 1 | 0 | 0,30 |
| 11 bíbor | `0x45` | 0 | 1 | 1 | 0,41 |
| 12 zöld | `0x50` | 1 | 0 | 0 | 0,59 |
| 13 kékeszöld | `0x51` | 1 | 0 | 1 | 0,70 |
| 14 sárga | `0x54` | 1 | 1 | 0 | 0,89 |
| 15 fehér | `0x55` | 1 | 1 | 1 | 1 |

A fényességbit színbit nélkül továbbra is feketét ad.

A `0x00` port állítja a keretszínt. A beírt érték 7., 5., 3. és 1. bitje a
fényesség, a zöld, a vörös és a kék; a belső keretregiszterben mindegyik
megkettőződik a szomszédos alsó bitbe:

```text
beírt érték          = IxGxRxB
keretregiszter       = IIGGRRBB
```

### Kimeneti jelút, kioltás és szinkron

A CRTC nem közvetlenül hajtja meg a televíziót. Az MA/RA, a
megjelenítés-engedélyező, a sorszinkron- és a képszinkronkimenete a TVC
megjelenítő áramköreire megy:

1. az MA/RA kiválaszt egy bájtot a videómemóriából, a színléptető regiszter
   pedig sorosítja;
2. a paletta- vagy a közvetlen színút a bájtból végleges IGRB szinteket állít
   elő;
3. a display enable vezérli a WSE keret-flip-flopot: aktív DE mellett a
   képterületet (papírt), egyébként a kerettárolót választja;
4. az NVRCL a sor- vagy képvisszafutás alatt törli az utolsó
   videóregisztert;
5. a CRTC nyers HS és VS kimenete külön SN74LS123 monostabilokat indít a
   vízszintes kioltáshoz, a sorszinkronhoz és a képszinkronhoz;
6. a formált szinkronjeleket egy NOR kapu egyesíti aktív alacsony kompozit
   szinkronná (NCSYNC) a PAL/RGB kimeneti áramkörök számára.

Az alaplap kapcsolási rajza (7. lap, a HBA és a HBA-2 alaplapon ugyanaz az
áramkör; lásd a [kapcsolási listát](../books/tvchardver/schematics/netlist/hba-07.md))
megadja az indítójeleket és az időzítő alkatrészeket:

| Impulzus | Indítás | R x C | Számított szélesség | Helye a firmware beállításával |
| --- | --- | --- | --- | --- |
| Vízszintes kioltás | HS felfutás | 6,8 kOhm x 4,7 nF | 11,8-14,4 µs (18,5-22,5 karakter) | C0=75-től kb. 93-97-ig |
| HSYNC | HS lefutás | 10 kOhm x 1 nF | 3,7-4,5 µs (6-7 karakter) | C0=77-től kb. 83-84-ig |
| VSYNC | VS felfutás | 30 kOhm x 10 nF | 111-135 µs (1,7-2,1 sor) | a 264. képsortól, C0=0 |

A szélességek a `K * R * C` képletből számított értékek, ahol a K az SN74LS123
adatlapjától függően 0,37 és 0,45 között van; TVC-n nem mérte meg őket senki. A
hardverkönyv a vízszintes kioltásra 25,26 µs-ot ír, de ez nem lehet a
szélesség: a firmware beállításával egy sorból csak 23,04 µs esik a
képterületen kívülre.

A HSYNC akkor indul, amikor a nyers HS véget ér. Az R3-ban megadott nyers
szélesség ezért eltolja a HSYNC-et és vele a képet. A firmware 2-es
szélességénél a kioltás 1,28 µs-mal megelőzi a HSYNC-et, ez a szinkron előtti
váll (front porch).

Az NCSYNC a NOR(HSYNC, VSYNC) jel, kiegyenlítő bevágások nélkül. A VSYNC elfedi
a bele eső egy-két HSYNC impulzust, és a saját kezdő éle C0=0-nál jön, nem a
HSYNC szokásos helyén. A televíziónak ezen át kell tartania a
sorszinkronizációt.

A függőleges kioltás a VS kezdetekor tárolódik. A CRTC MA9 címkimenete törli a
kioltó tárolót, és ezzel újra engedi a videójelet. A kioltás tehát a TVC
CRTC-jelekkel vezérelt áramkörének tulajdonsága, nem palettaszín, és nem a
firmware szokásos regiszterértékeiből következő tartomány.

A hardverkönyv (73. oldal) a tárolót a 28. ábra 8-as egységében lévő R-S
flip-flopként írja le. A VS állítja be, ami alacsonyra húzza az NVRCL jelet, és
törli az utolsó videóregisztert. Egy alkalmasan megválasztott CRTC-címvonal
(az MA9) törli. Az MA9 tehát olyan időzítő, amely történetesen illik a firmware
geometriájához, nem a képkocka szerkezetét jelző jel.

Az MA a teljes soron át számol, a keret és a visszafutás alatt is, ezért az MA9
512 címen át (8 darab 64-es sor) alacsony, majd 512-n át magas. A kioltás
feloldásának helye így az R12-R13 S kezdőcímétől függ. A firmware szokásos
időzítésével a VS a 66. sorban kezdődik (264. képsor):

| S | MA9 a VS kezdetekor | Kioltás a VS kezdete után |
| --- | --- | ---: |
| `0x0000` (firmware) | alacsony; a 71. sorban, C0=64-nél emelkedik | kb. 21 képsor |
| `0x0200` | már magas | nincs |
| `0x0380` | épp most lett alacsony | kb. 29 képsor (a legtöbb) |

Általában tehát a függőleges kioltás 0 és körülbelül 29 képsor között van, és
változik, amikor a program az R12-R13-mal görget. A 16 soros VS impulzust és a
képterületet ez nem érinti: a következő képterület továbbra is 50 képsorral a VS
kezdete után indul. A többletkioltás a televízió képvisszafutásába és a felső
túlpásztázásba (overscan) esik, ezért valódi készüléken valószínűleg nem
látszik. Egy nagyobb felső keretet mutató emulátorban viszont látszhat, legfeljebb
körülbelül 7 fekete sorként, vagy keretszínként ott, ahol rendesen kioltás
volna.

A kapcsolási rajz szerint a tároló két keresztbe csatolt NOR kapu, amelyet a
formált VSYNC szintje állít be, nem a nyers VS:

- Amíg az MA9 magas, a függőleges kioltás ki van kapcsolva, VSYNC alatt is.
- Amíg a VSYNC magas és az MA9 alacsony, a függőleges kioltás be van kapcsolva.
  Ha az MA9 az impulzus alatt lesz alacsony, a kioltás ott kezdődik.
- Ha mindkettő alacsony, a tároló megtartja az állapotát. Csak az MA9 oldja fel.

Ha az MA9 soha nem emelkedik, például R1 = 0 vagy 1 és nulla kezdőcím mellett,
az áramkör az első VSYNC után feketén tartja a kimenetet. Ez a rajzból
következik, hardveren nem volt ellenőrizve. A könyv szerint a VS a 268. tévésoron
kezdődik, de nem derül ki, hogyan számolja a sorokat.

A display enable egy karakterenként egyszer, a DEB felfutó élénél órajelezett
flip-flopon keresztül jut a keret/képterület választóhoz. Ez egyben a CRTC
órajelének lefutó éle, ahol a CRTC a következő karakterre lép, ezért a flip-flop
azt a szintet veszi át, amely a karakter végén a DE-n volt. A karakter közben
történő DE-váltás így egész karakternyi keretként vagy képterületként
jelenik meg, nem félként. Ez is a rajzból levezetett állítás, nem mérés.

A program átprogramozhatja a CRTC-t. A számlálók és a címgenerátor akkor is
futnak tovább, ha egy beállított szinkronhely elérhetetlen; az a kimenet
egyszerűen nem ad impulzust. A televíziót modellező emulátornak ezért a képzárat
a formált kimeneti szinkronjelekből kell származtatnia, nem az R0/R2 vagy
R4/R7 értékekből, és nem a szokásos 100 x 314-es firmware-geometriából.

### Kurzormegszakítás

A hardverkurzor elsősorban időzítőjel. A szokásos programok maguk rajzolják a
szöveget és a látható kurzort a képmemóriába. Az R14-R15 és a kurzor
raszterbeállítása azt határozza meg, hol kéri a CURSOR a közös megszakítást. Az
induló firmware az aktív kép utolsó bájtjára teszi a kurzort, de a program
elmozdíthatja, és vele mozog a megszakítás is.

Ilyen, a programokból is látható állapotra a VT-DOS mindennapos példa: az
R14-R15-öt `0x0AFF` értéken hagyhatja, így a közös kurzor/hang megszakítás az
utolsó aktív képsorról a 43. karaktersorra kerül. A CRTC-t át nem programozó
programok ezt az időzítést öröklik.

### Az MC6845 változatainak TVC-n fontos eltérései

A 6845-ös család nem egységes, és a raszteridőzített vagy regisztereket átíró
programok láthatják a különbségeket. Az alábbi pontok a Motorola MC6845 és
közeli rokonai viselkedését írják le, valódi IBM CGA, BBC Micro és Amstrad CPC
hardveren mért eredmények alapján. A legrészletesebb forrás az *Amstrad CPC CRTC
Compendium* (a v1.8 alapján ellenőrizve), amely az MC6845-öt a CPC „2-es típusú CRTC”-jeként tárgyalja.
TVC-n még egyik sincs megerősítve, ezért várható modellként kell kezelni őket,
nem igazolt TVC-tényként. A források a
[Külső alkatrész-hivatkozások](#külső-alkatrész-hivatkozások) részben vannak.

A szöveg a Compendium számlálóneveit használja:

- C0: vízszintes karakterszámláló, 0-tól R0-ig;
- C9: raszterszámláló a karaktersoron belül, 5 bites;
- C4: karaktersor-számláló, 7 bites;
- C5: a függőleges kiegészítés sorszámlálója.

Nem mindegy, melyik alkatrész van a gépben:

| Alkatrész | CPC-típus | A TVC-programok számára fontos eltérések |
| --- | ---: | --- |
| Motorola MC6845; Hitachi HD6845R (HD46505R) | 2 | rögzített 16 soros VSYNC; R3=0 esetén 16 karakteres HSYNC; nincsenek késleltetőbitek az R8-ban; az R12-R13 csak írható; szellem-VSYNC a HSYNC alatt; hiba az R7 átírásakor |
| Hitachi HD6845S, UMC UM6845 | 0 | programozható VSYNC-szélesség (az R3 4-7. bitje, a 0 jelentése 16); R3=0 esetén nincs HSYNC; késleltetőbitek az R8-ban; olvasható R12-R13 |
| UMC UM6845R | 1 | rögzített 16 soros VSYNC; R3=0 esetén nincs HSYNC; állapotregiszter; a kezdőcímet a 0. sor alatt végig újratölti |
| MC6845-1 | — | programozható VSYNC-szélesség és késleltetőbitek az R8-ban, a Compendium összehasonlító táblázatai szerint |

A HD6845R azért szerepel az első sorban, mert a CGA-kutatás szerint az R7
kezelése megegyezik az MC6845-ével. A Compendium nem vizsgálta. A CGA-kutatás
szerint a HD6845S VSYNC-szélessége programozható, és ezzel a Compendium is
egyetért, egy másik CPC-forrás (Grim) viszont ezt csak az ASIC-alapú 3-as és
4-es típusról állítja.

**Regiszter-hozzáférés.** A Compendium mérései MC6845-ös CPC-n:

- A címregiszternek csak az alsó 5 bitje számít, így a 32-255 választások a
  0-31. regisztert ismétlik.
- Csak az R14-R15 kurzor- és az R16-R17 fényceruza-regiszter olvasható vissza.
  Az azonosításról szóló fejezet csak az R16-R17-et sorolja fel.
- Minden más regiszter olvasása, az R12-R13-é is, `0x00`-t ad.
- Az MC6845-nek nincs állapotregisztere.

A [CRTC-portok](#crtc-portok) két ponton eltér ettől: a TVC dokumentációja
megengedi az R12-R13 olvasását, és a csak írható regiszterekre a `0xFF` a
javasolt érték. Vagy más alkatrész van a TVC-ben, vagy a TVC busza másképp
olvas, mint a CPC-é. Még nyitott kérdés, melyik TVC-alaplapon milyen CRTC van,
ezért a programok ne építsenek az R12-R13 olvasására.

A TVC hardverkönyve mindkét irányba mutat. Az áramköri fejezetek „M 6845”-nek
nevezik az alkatrészt, a CRTC-fejezet (6.2.2.) viszont Hitachi lábneveket
használ (DISPTMG, CUDISP), és azt írja, hogy az R3 4-7. bitje a
VSYNC szélességét adja képsorban, ahol a 0 jelentése 16. Ez a HD6845S
viselkedése. Egy ilyen alkatrész a firmware R3=`0x32` értékével 16 helyett 3
soros VS-t adna. A szélesség csak a VS-monostabilon keresztül jut a
televízióhoz, de meghatározza, meddig marad hatástalan a további R7-egyezés.

**Szinkronszélességek.** Az MC6845-ön a VS mindig 16 képsorig tart, bármi van az
R3 4-7. bitjében. A TVC `0x32` értéke tehát csak a 2 karakteres sorszinkront
állítja be. Ha az R3 alsó nibble-je 0, a HSYNC 16 karakteres; az MC6845-ön a
HSYNC nem kapcsolható ki. Amíg a VS aktív, a további R7-egyezések hatástalanok,
és az R7 átírása sem rövidíti meg az impulzust. A TVC-n a nyers HS és VS
impulzust külső monostabilok formálják újra. A VS szélessége nem jut el a
televízióig, a HS szélessége viszont számít: a HSYNC akkor indul, amikor a nyers
HS véget ér (lásd
[Kimeneti jelút, kioltás és szinkron](#kimeneti-jelút-kioltás-és-szinkron)).

**Mikor indul a VSYNC.** Az MC6845 minden karakterórajelnél összeveti a C4-et az
R7-tel, nem csak a sor elején:

- A VS azonnal indul, amint a C4 eléri az R7-et.
- A VS akkor is indul, ha az R7 új értéke megegyezik az aktuális C4-gyel. Ilyenkor
  úgy számol, mintha annak a képsornak az elején kezdődött volna, ezért az
  impulzus a sorból már eltelt résszel hamarabb ér véget.
- A függőleges kiegészítés alatt elért sor is egyezhet az R7-tel.
- A C4=R7 egyezés egyetlen impulzust ad. Újabb csak azután jöhet, hogy a kettő
  már eltért egymástól, ezért az a képkocka, amely végig az R7 sorában marad,
  nem kap második VSYNC-et.

**Szellem-VSYNC a HSYNC alatt.** Ha az R7-egyezés aktív HSYNC alatt történik
(C0=R2-től C0=R2+R3-ig), az MC6845 „szellem” VSYNC-et indít. Ez elindítja a 16
soros VSYNC-időzítőt, így valódi VSYNC nem kezdődhet, a VS lábat viszont soha
nem hajtja meg. Ezért `R2 + R3 > R0` esetén (a sor végén még aktív HSYNC)
egyáltalán nincs VSYNC. A TVC szokásos értékei (R2=75, R3=2, R0=99) messze
vannak ettől. Az a raszterkód, amely az R2-t vagy az R3-at a sor vége felé tolja,
elveszítheti a TVC képszinkronját és a VS által indított kioltást. Az R2=0
dokumentált kivétel: ott a VSYNC megmarad.

**A HSYNC további hatásai az MC6845-ön:**

- Ha a HSYNC a C0=0 helyen aktív, a display enable nem kapcsol vissza a sor
  elején.
- Ha a HSYNC a C0=0 helyen aktív, a képkockavég-vizsgálat kimarad, így a C4
  túlfut az R4-en, és nem tér vissza 0-ra.
- A HSYNC alatti R4- vagy R9-írás nem tudja élesíteni a képkockavég-állapotot.

Ehhez `R2 + R3 > R0 + 1` vagy R2=0 kell. A VSYNC egy karakterrel hamarabb, már
`R2 + R3 = R0 + 1` esetén elvész.

**A képkocka végének eldöntése.** C0=0-nál az MC6845 „utolsó sor” állapotba
kerül, ha C4=R4 és C9=R9. Ez utána nem vonható vissza: a következő sor
C4=C9=0-val indul, akkor is, ha az R4 vagy az R9 a sor hátralévő részében
megváltozik. HSYNC-en kívül egy sor közbeni R4- vagy R9-írás is beállíthatja ezt
az állapotot, a képkocka első sorát kivéve. Egy sor nem zárhatja le a
képkockát, ha a C4=R4 és C9=R9 egyezés az előző sor utolsó HSYNC-karakterénél
még fennállt. Ezért az egysoros képkockák (R4=R9=0) nem működnek, és a C4
túlfut, hacsak az R9 vagy az R4 annál a karakternél el nem tér, és utána vissza
nem áll. A Hitachi alkatrészeken végzett BBC
Micro-kutatás hasonló ablakot talált: a döntés az utolsó képsor kezdete után
körülbelül két karakterórajellel tárolódik el.

**A számlálók körbefordulása.** A C9 körbefordulását a Compendium dokumentálja.
Ha az R9 az aktuális C9 alá csökken, a C9 nem áll meg: 31-ig számol, 0-ra fordul,
majd felszámol az új R9-ig. A C4 ugyanígy viselkedik 7 bites számlálóként. Ha
tehát az R4 az aktuális sor alá csökken, a képkocka a 127. soron túl fut,
mielőtt körbefordul. A VSYNC továbbra is elindul minden elért soron, amely
egyezik az R7-tel. Ezek hosszan elnyúló képkockák, nem rövidek. A televíziót
modellező emulátornak hagynia kell, hogy megtörjék a képszinkronizációt, nem
szabad levágnia őket.

**Függőleges kiegészítés.** Az MC6845 a kiegészítő sorokat külön C5 számlálóval
számolja, és a C4 közben tovább lép. A TVC értékeivel (R4=77, R9=3, R5=2) a két
kiegészítő sorban C4=78 és C9=0-1. Az a sor, amely a kiegészítés alatt egyezik
az R7-tel vagy az R6-tal, ugyanúgy viselkedik, mint bármely más sor. Ha az R4 vagy az R9 a
kiegészítés előtti utolsó sorban változik meg, a C9 az új R9-et követi. Ha az R5 a
kiegészítés alatt C5+1-re változik, a kiegészítés azonnal véget ér. Kisebb
értéknél a C5 körbefordul.

**Kezdőcím és sorcímek.** A TVC-n az új kezdőcím csak a következő képkocka
elején lép életbe. Ezt írja a TVC hardverkönyve, és ez egyezik a TVC
viselkedésével. Az R12-R13 írása soha nem változtatja meg az éppen megjelenített
képkockát. A TVC-programok ezért a képkocka alatt bármikor beírhatják a
kezdőcímet, és számíthatnak rá, hogy a következő képkocka első sorától
érvényes.

A Compendium bemutatja, hogyan történik ez az MC6845-ön belül. Az áramkör a futó
címtől (MA) külön tart egy sorkezdet-mutatót (VMA'):

- Minden karaktersor utolsó rasztersorán a mutató átveszi az aktuális MA-t,
  amikor a C0 eléri az R1-et. A következő karaktersor minden rasztersora innen
  indul.
- A képkocka utolsó sorában C0=R1-nél a mutató ehelyett az R12-R13-ból
  töltődik. A következő képkocka innen indul.
- A TVC szokásos értékeivel ez az utolsó sor a második kiegészítő sor, amely nem
  látszik. A C0=R1 pont utáni írás (a képkocka utolsó 36 karakterórajele) már
  elkésett, így az új cím egy képkockával később jelenik meg.
- Ha R1 > R0, a C0 soha nem éri el az R1-et. A mutató nem lép, az R12-R13 nem
  töltődik be, így minden sor ugyanazt a címet ismétli.
- R1=0 esetén a C0 még azelőtt eléri az R1-et, hogy az „utolsó sor” állapot
  eldőlne. A mutató ilyenkor a következő képkocka első soránál veszi át az
  R12-R13-at, és egy hiba miatt csak ÉS művelettel: a régi cím bitjei
  törölhetők, de nem állíthatók be. R1=0 mellett a nulla cím nulla marad,
  bármi van az R12-R13-ban.
- Más alkatrészek C4=C9=C0=0-nál közvetlenül az R12-R13-ból töltenek. Az UM6845R
  ezt a teljes 0. sor alatt teszi, a TVC hardvere viszont nem.

**Display enable (R1, R6, R8).**

- Az R1=0 az egész sort kioltja.
- Az R1- és R6-egyezést minden karakterórajel vizsgálja, így az átírásuk az
  aktuális soron belül hat.
- A C4=R6 a következő képkockáig kikapcsolja a képterületet, és felülírja az
  R1-et. Kivétel a képkocka első sora, ahol R6=0 mellett a display enable minden
  karakter első felében magas, a második felében alacsony. A TVC a második
  felet mintavételezi, ezért ez a sor várhatóan keret. Ha az R6 ebben a sorban
  megnő, a képterület visszatér, de amint a C0 eléri az R1-et, a megjelenítés a
  képkocka végéig kikapcsol.
- R1 > R0 esetén az MC6845 a display enable-t mégis elejti fél karakterre,
  mielőtt a C0 visszatér 0-ra. A CPC-n ez egy bájtnyi keret.
- Az MC6845 R8 regiszterében csak a váltottsoros bitek vannak. Megjelenítés- és
  kurzorkésleltetés nincs, ezért ez a keretdarab nem kerülhető el.

**R0-értékek.** A Compendium szerint az MC6845 bármilyen R0-értéket elfogad,
egészen 0-ig, és a többi számlálója nem zavarodik meg. Az új R0 azonnal
érvényes, és a C0 soha nem fut túl rajta. Ez eltér a Hitachi alkatrészektől: a
BBC- és CPC-kutatás szerint azok számlálókezelése R0=2-3 alatt törékeny, az
R0=1-re épülő trükkök egy két karakterórajeles ablakba eső írást
igényelnek.

**Fantom-VSYNC az R7 írásakor.** Az R7 írása MC6845-ön vagy HD6845R-en egy
képkocka erejéig hamis képszinkront okozhat, akkor is, ha az aktuális sor sem a
régi, sem az új R7-tel nem egyezik. IBM CGA kártyákon mérve a hiba egy 16
képsoros fekete sávot adott, amely a képsor közepén kezdődött. Az új R7 ettől
még érvényes, és a következő valódi VSYNC a beállított sorra esik. A hiba attól
függ, hogyan esik a CPU írása a karakterórajelhez képest, ezért időszakos, és
érzékeny a hőmérsékletre. A feltételezett ok az, hogy az összehasonlító egy
félig frissült R7-et lát. Az MC6845-ön minden hibás eset megfelelt ezeknek a
feltételeknek, ahol `r` az aktuális sorszámláló, `f` a régi, `t` az új R7
(mindegyik 7 bites):

```text
(r & 7) == (f & 7)
(r & ~f & 0x78) == 0
(f & (t ^ r) & 0x78) == 0
(r & ~t & 0x0F) == 0
```

Egy adott `(f, t)` párnál csak egyetlen sor hibázhat:

```text
r_glitch = (f & t & 0x78) | (f & 7)
```

Az R4 fölötti sorokat egy szokásos képkocka soha nem éri el, ezért az a pár,
amelynek `r_glitch` értéke nagyobb az R4-nél (a firmware szokásos értékeivel 77),
biztonságos. A legrosszabb eset a 0. sor. A HD6845R az MC6845 összes hibás
esetében hibázik, és azokon kívül másokban is. Más utángyártott alkatrészek
eltérnek, és legalább egy egyáltalán nem hibázik. A Hitachi későbbi adatlapjai
szerint a működés közbeni regiszterátírásra nem vállalnak garanciát.

A TVC-n egy fantom-VS beállítaná a függőleges kioltás tárolóját, amíg az MA9 nem
törli, és elindítaná a képszinkron monostabilját. A várható hatás egy kioltott
sáv és egy képkockányi megzavart képszinkronizáció. Ez a TVC áramköreiből levont
következtetés, nem megfigyelés. Az R7-et változtató program akkor írja a
regisztert, amikor az aktuális sor nem lehet `r_glitch`, vagy fogadja el az egy
képkockányi zavart.

**Tisztázatlan eltérések.** Ugyanez a CGA-kutatás az R6 átírásakor is
furcsaságokat látott, és ugyanazt az okot gyanítja. BBC-tesztek szerint az R6=0,
az R1=0 és az R1=255 másképp viselkedik a Hitachi és a VLSI alkatrészein. Egyes
Hitachi alkatrészek soha nem jelenítik meg a sor utolsó karakterét, a VL68C45
igen. Az MC6845-re ezek az esetek a fent leírtakon túl nincsenek
feltérképezve.

**Mit mond maga az adatlap.** A Motorola MC6845 adatlapjának két kiadását
vettük alapul: az 1977-est (Advance Information) és egy későbbit. Ezek megadják
a regiszterek jelentését és szélességét, a rögzített 16 képsoros VSYNC-et, és
azt, hogy az R12-R13 a függőleges kioltás utáni első cím. Feltételük R1 < R0,
R2 > R1, R2+R3 < R0, R6 < R4 és R6 <= R7 <= R4. Azt nem írják le, mi történik e
határokon kívül, vagy ha a regiszterek futó képkocka közben változnak. Az erre
adott fenti válaszok a Compendiumból és a többi kutatásból származnak.

A kiadások két helyen eltérnek egymástól vagy a kutatástól:

- Az 1977-es kiadás szerint az áramkör a függőleges visszafutás alatt az
  R1 x R6 címen befagyasztja az MA-t, de már tervezik a módosítását. A későbbi
  szerint az MA és az RA tovább számol.
- A későbbi kiadás szerint az R3 0 szélessége nem ad HSYNC-et. A Compendium 16
  karaktert mért.

**Kérdések egy valódi TVC-n végzett próbához.** Ha az áramkör a visszafutás
alatt is lépteti az MA-t, ezek egyike sem érinti a firmware képét.

1. Számol-e az MA a függőleges visszafutás alatt? Ha az áramkör befagyasztja, a
   firmware beállításával az MA `0x0F00` marad, így az MA9 magas, és egyáltalán
   nincs függőleges kioltás.
2. R3=0 esetén nincs HSYNC, vagy 16 karakteres?
3. Melyik sorban töltődik be az R12-R13, ha az R5 nem 0: az utolsó kiegészítő
   sorban, vagy az R4 sorának utolsó képsorában? A Compendium „a képkocka utolsó
   sorát” írja, amelyet a C4=R4 és C9=R9 egyezéssel határoz meg, de a
   kiegészítés esetét nem mutatja be. A két sor közötti írás eldönti. A C0=R1
   utáni írás mindkét sorban elkésett.
4. Alacsony-e a CURSOR a megjelenített területen kívül? Ettől függ, hogy a
   keretbe eső kurzorcím ad-e megszakítást.

### Váltottsoros mód, késleltetés és fényceruza

A TVC szokásos kimenete nem váltottsoros. Az eredeti MC6845 R8 regiszterében
nincsenek megjelenítés- vagy kurzorkésleltető bitek, csak a váltottsoros bitek
léteznek. A váltottsoros mód viselkedése CRTC-típusonként eltér, és TVC-programok
ritkán használják. A fényceruza strobe-jele a bővítőcsatlakozóra van
kivezetve, és ha megvalósítják, az aktuális frissítési címet kell az
R16-R17-be tárolnia.

## Billentyűzet

A billentyűzet 10 x 8-as, aktív alacsony mátrix (hardverkönyv, 3.3.2. fejezet,
10. ábra):

- a sor számát a `0x03` port 0-3. bitjére kell írni;
- a nyolc oszlopbit a `0x58` portról olvasható;
- a nulla bit lenyomott,
- az egyes bit felengedett billentyűt jelent;
- a be nem kötött sorok (10-15) olvasása `0xFF`.

### Mátrix

| Sor | C0 | C1 | C2 | C3 | C4 | C5 | C6 | C7 |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `5` | `3` | `2` | `0` | `6` | `í` | `1` | `4` |
| 1 | `^` | `8` | `9` | `ü` | `*` | `ó` | `ö` | `7` |
| 2 | `t` | `e` | `w` | `;` | `z` | `@` | `q` | `r` |
| 3 | `]` | `i` | `o` | `ő` | `[` | `ú` | `p` | `u` |
| 4 | `g` | `d` | `s` | `\` | `h` | `<` | `a` | `f` |
| 5 | Backspace/Delete | `k` | `l` | `á` | Return | `ű` | `é` | `j` |
| 6 | `b` | `c` | `x` | Shift | `n` | Lock | `y` | `v` |
| 7 | Alt | `,` | `.` | Esc | Ctrl | Szóköz | `-` | `m` |
| 8 | Ins | Fel | Le | Tűz | Gyorsítás | Jobbra | Balra | - |
| 9 | - | Fel | Le | Tűz | Gyorsítás | Jobbra | Balra | - |

A 8. és a 9. sor a botkormányoké; a billentyűzet billentyűi közül csak az Ins van
rajtuk. A 8. soron a billentyűzet beépített botkormánya (csak fel/le/balra/jobbra,
tűz- és gyorsítógomb nélkül) és az egyik külső botkormány-csatlakozó osztozik. A
9. sor a másik külső csatlakozóé. A hardverkönyv ellentmondásos abban, hogy
melyik csatlakozó (CH6 bal, CH7 jobb) melyik soron van: a szöveg és a 10. ábra a
jobb botkormányt teszi a 8. sorra, a csatlakozótáblázat és a blokkvázlat viszont
a CH6-ot a 8., a CH7-et a 9. sorra. A 10-15. sor semmit sem választ ki, és
`0xFF`-et ad.

A gazdagép billentyűzetének automatikus leképezése, az Unicode-bevitel, az AltGr
kezelése és a beragadó billentyűk elkerülése az emulátor felületének dolga; ezt
az [rtvc.md (angol)](../info/rtvc.md#keyboard-input) írja le.

## Hang és időzítő

### Regiszterek

A hang útja három írást használ:

```text
0x04 port, 0-7. bit   a frekvenciaosztó alsó bájtja
0x05 port, 0-3. bit   a frekvenciaosztó felső nibble-je
0x05 port, 4. bit     az időzítő oszcillátorát az amplitúdóvezérlésre kapcsolja
0x05 port, 5. bit     az időzítő megszakításának engedélyezése
0x06 port, 2-5. bit   négybites amplitúdó/DAC érték
```

Ugyanez az osztólánc állítja elő a `Tx/RxCLK` jelet is, a soros kártya
átviteli órajelét a bővítőcsatlakozón. Az osztó változtatása ezért a soros
sebességet is megváltoztatja.

Legyen `n` a 12 bites osztó:

```text
n = ((port05 & 0x0F) << 8) | port04
```

A hallható oszcillátor frekvenciája:

```text
f = 3,125,000 / 16 / (4096 - n)
  = 195,312.5 / (4096 - n) Hz
```

Az `n = 0xFFF` leállítja az oszcillátort.

### Osztó és kimenet

A programozható fokozat `4096-n` CPU-órajelet számol. Az átvitele egy négybites
számlálót léptet. Ennek a 3. bitje a négyszögjel-kimenet: nyolc átvitelig
alacsony, majd nyolc átvitelig magas.

Ha a `0x05` port 4. bitje be van állítva, ez a négyszögjel kapuzza a négybites
amplitúdót. Ha a 4. bit törölve van, az amplitúdóérték közvetlenül DAC-szintként
jelenik meg, így a program lépcsős hullámformát állíthat elő.

Az amplitúdófokozat egypolaritású; a kimenet váltakozó áramú csatolású, ezért az
állandó DAC-szint nem ad tartós jelet. A hang az RF modulátorra és a kompozit
videócsatlakozó 5. lábára is eljut.

### Analóg kimeneti fokozat

Az amplitúdófokozat ellenállásos DAC, amelyet négy CD4001 NOR kapu hajt meg
(HBA `B3`, HBA-2 `A3`). Minden kapu egyik bemenete a tárolt amplitúdóbitre, a
másik a kapuzott négyszögjelre csatlakozik, amely közvetlen DAC módban alacsony.
Minden kapukimenet egy ellenálláson át egy közös csomópontra megy, amelyet
12 kOhm köt a földre; ez a csomópont a `SOUND` jel. Benedek–Monok szövege
1,2 kOhmot ír, de a kapcsolási rajzon 12 kOhm olvasható.

```text
0x06 port, 2. bit   82 kOhm   (LSB)
0x06 port, 3. bit   39 kOhm
0x06 port, 4. bit   20 kOhm
0x06 port, 5. bit   10 kOhm   (MSB)
terhelés            12 kOhm a földre
```

Minden ellenállás mindig 0 V-ot vagy +5 V-ot lát, ezért a terhelés minden kódnál
azonos, a szint pedig a magas bitek vezetéseinek összegével arányos. A súlyok
12,2 : 25,6 : 50 : 100 a pontos 12,5 : 25 : 50 : 100 helyett, így a 16 lépcső
majdnem, de nem teljesen egyenletes. A 15-ös kód körülbelül 3,5 V, a CMOS
kimeneti ellenállását nem számítva. A csomópont forrásimpedanciája körülbelül
3,7 kOhm.

Az alaplapon a `SOUND` jelen egyetlen kondenzátor van, egy kis szűrő a föld felé
az AV csatlakozó mellett: a HBA-2-n a `C11`, 1 nF; a neki megfelelő HBA `C107`
értéke nincs feltüntetve. A 3,7 kOhmos forrással ez 43 kHz körüli töréspont,
tehát a gépből kilépő jel még lényegében négyszögjel. A látható lekerekítés és
esés kívülről jön: az RF út a modulátorba (HBC kártya, a TDA5660 FM
hangbemenete) a soros `C2`–`R8` csatoláson keresztül megy, a tévé FM
hangvevője pedig a szabványos utóelnyomást (PAL területen 50 µs) és
a saját váltakozó áramú csatolását alkalmazza. Az AV csatlakozó közvetlenül a
monitor hangbemenetére megy, ott csak annak a bemenetnek a csatolása számít. A
HBC rajzain nincsenek alkatrészértékek.

### Az időzítő újraindítása és megszakítása

A `0x5B` vagy `0x5F` port olvasása:

- újratölti a programozható osztót az aktuális osztóértékből;
- törli és újraindítja a négybites számláló fázisát;
- nem használt, nyitott busznak megfelelő értéket ad vissza.

Az újraindítás az `IN` utasítás I/O-ciklusában történik (lásd
[Az I/O-ciklus időzítése](#az-io-ciklus-időzítése)), ezért az utasításnak a
porthozzáférés előtti órajelei még a régi periódusba számítanak.

Ha a `0x05` port 5. bitje engedélyezett, a négybites számláló teljes
körbefordulása kéri a közös kurzor/hang megszakítást. A kazettás firmware ezt
megfelelő osztóval körülbelül 20 ms-os időalapként használja.

A raszteridőzített programok sormegszakításként is használhatják az időzítőt: a
`0xFE7` osztó 25 órajeles periódust és 400 T-állapotonként, azaz két szokásos
képsoronként egy megszakítást ad. Az ilyen effektus csak akkor kerül a hardver
szerinti raszterhelyre, ha a porthozzáférések, az időzítőt indító, lefutó élre
érkező kurzormegszakítás és a megszakítás nyugtázása is utasításon belül pontosan
van időzítve.

## Kazettaillesztő

A kazettahardver szándékosan egyszerű; a modulálást és a dekódolást a ROM
programja végzi.

### Bemenet

Az erősített, négyszögesített kazettabemenet ECIN néven az állapotport 5.
bitjén jelenik meg:

```text
IN 0x59 vagy 0x5D
5. bit = a kazettabemenet aktuális szintje
```

A betöltőprogram az átmenetek közötti időt méri, és ebből különbözteti meg az
FSK hangokat, ezért minden szintváltás CPU-ciklusnyi pontossággal számít.

### Kimenet

A `0x50-0x57` tartomány bármely elérése, olvasás és írás egyaránt, átbillenti a
kazettakimenet flip-flopját. A felvételi hullámformát a program a billentések
közötti idővel alakítja ki.

### Analóg jelutak

Mindkét jelút az alaplap 5. rajzlapján van (elöl a HBA, zárójelben a HBA-2
alkatrésznevei). Az értékek a két alaplapon megegyeznek, a bemeneti műveleti
erősítő tápfeszültségét kivéve.

**Kimenet.** Az `NMFCK` egy 74LS109 J-K flip-flopot órajelez, ez az `E7`
(`J20`), magas J és alacsony K̄ bemenettel, így az I/O-hozzáférést lezáró felfutó
élen billen át. A `Q` kimenet egy osztón és szűrőn át mindkét
kazettacsatlakozó 1. lábát hajtja meg:

```text
Q --R9 (R34) 12k--+-- kazettakimenet (1. láb)
                  |
        R8 (R35) 1k a földre, C110 (C4) 47 nF a földre
```

Az LS-TTL körülbelül 3,4 V-os magas szintje a csatlakozón körülbelül 0,26 V-ot
ad; a kezelési útmutató 200 mVpp-t ír. A forrásimpedancia 12k‖1k = 923 Ohm, így
a 47 nF elsőrendű aluláteresztő szűrőt alkot: τ = 43 µs (136 CPU-ciklus), a
töréspont 3,7 kHz körüli. A kimenet egypolaritású (kb. 0-0,26 V), az
egyenáramú összetevőt a magnó bemeneti csatolása távolítja el.

**Bemenet.** Mindkét csatlakozó 3. lába egy hiszterézises µA741
komparátorra megy, ez az `A3` (`A7`):

```text
kazettabemenet (3. láb) --C9 (C10) 100n--R13 (R76) 12k--+-- invertáló bemenet
                                                        |
                             R11 (R75) 12k a földre, C21 (C23) 4,7 nF a földre

nem invertáló bemenet: R12 (R74) 12k a földre, R54 (R73) 1M a kimenetről
kimenet --R10 (R72) 12k-- ECIN (5. állapotbit, a 10. rajzlap pufferén át)
```

- **Sáváteresztés.** A bemeneti osztó megfelezi a jelet. A 100 nF a 24 kOhmmal
  körülbelül 66 Hz-nél felüláteresztő szűrőt ad, a magnó saját kimeneti
  impedanciája nélkül számolva. A 6 kOhmos Thevenin-forrás a 4,7 nF-dal
  aluláteresztő: τ = 28 µs (88 ciklus), a töréspont 5,6 kHz körüli.
- **Fordított kimenet.** A jel az invertáló bemenetre megy, ezért az `ECIN` a
  kazettajel polaritásának fordítottja. A magnók amúgy is szabadon
  fordíthatnak, és a ROM olvasója csak az átmenetek közötti időt használja.
- **Hiszterézis.** Az 1M és a 12k közötti pozitív visszacsatolás a küszöböket a
  műveleti erősítő kimeneti lengésének ±1,2 %-ára teszi az invertáló bemeneten
  mérve; a csatlakozón az osztó miatt ennek kétszerese. A HBA ±5 V-ról táplálja
  az erősítőt: a körülbelül ±3,5 V-os lengés körülbelül ±85 mV-ot, vagyis
  0,17 Vpp körüli sávot ad a csatlakozón. A HBA-2 ±12 V-ot használ:
  körülbelül ±10,5 V-ból körülbelül ±250 mV, azaz 0,5 Vpp körüli sáv lesz. A
  jelnek szűrés után is túl kell lépnie ezt a sávot. A kezelési útmutató
  0,8-5 Vpp-t ír elő.
- **Élkésleltetés.** A µA741 jelváltozási sebessége körülbelül 0,5 V/µs, ezért
  az `ECIN` a komparátor átbillenése után valamivel később lépi át a
  TTL-küszöböt. A HBA-n ez felfutásnál körülbelül 10, lefutásnál 4 µs, a HBA-2-n
  körülbelül 24 és 18 µs. A két késleltetés eltér, ezért minden félperiódus
  néhány µs-mal hosszabb vagy rövidebb lesz, a felfutó éltől felfutó élig mért
  teljes periódus hossza viszont megmarad. Ez a késleltetés a szűrőén felül
  értendő.

**Sebességhatárok.** Ezek az időállandókból következnek, nem mérésből. Egy
elsőrendű fokozat a beállt szint utáni élt 0,69 τ idővel késlelteti. A rövid h
félperiódus utáni él hamarabb jön, nagyjából legfeljebb τ·e^(-h/τ)/2 idővel,
ezért a vegyes hosszúságú félperiódusok a jelmintától függő bizonytalanságot
(jittert) adnak.

- **Tiszta tartomány.** A kimenet τ = 136 és a bemenet 88 ciklusos
  időállandójával a körülbelül 400 ciklus (128 µs, kb. 3,9 kHz alatti hangok)
  fölötti félperiódusoknál ez néhány ciklus. A ROM legrövidebb félperiódusa, az
  1-es bit 603 ciklusa, a kimeneti τ körülbelül 4,4-szerese.
- **Romlás.** Körülbelül 200 ciklus (64 µs, kb. 7,8 kHz fölötti hangok) alatt a
  felvett amplitúdó csökken, az éleltolódás pedig több tíz ciklusra nő. A bemenet
  hiszterézise ekkor erős jelet kíván, és a bemeneti komparátor késleltetése a
  félperiódus számottevő része lesz.
- **A magnó.** A szokásos kazettás magnók körülbelül 8-12 kHz-ig visznek át, és
  nyávogást, remegést és fejállási hibát adnak hozzá, így a turbóformátumnál
  gyakran a magnó a szűkebb korlát. A gyakorlati határ ezért nagyjából 200-300
  ciklusos félperiódus, a ROM sebességének két-háromszorosa, úgy, hogy a
  legrövidebb és a leghosszabb félperiódus elég távol maradjon egymástól ahhoz,
  hogy a jitter ellenére is megkülönböztethető legyen.

### Motor

A `0x05` port 6. és 7. bitje hajtja meg a kazettamotor-vezérlő kimeneteket. A
szalag akkor halad, ha bármelyik kimenet aktív:

```text
motor_on = (port05 & 0xC0) != 0
```

Mindkét kimenet egy-egy nyitott kollektoros tranzisztor a két kazettacsatlakozó
egyikén (lásd [Kazetta](#kazetta-6-7)).

## Nyomtatóillesztő

A nyomtatóport csak kimenő, Centronics típusú illesztő: nyolc adatvonal, egy
strobe (`NDSTRB`) a nyomtató felé, és egy nyugtázás (`NACK`) onnan vissza. BUSY
vagy papírkifogyás-bemenet nincs.

- A `0x01` port írása tölti a 8 bites adatregisztert. A reset törli, így a
  nyomtató NUL-t lát.
- A `0x06` port minden írása a 7. bitet a strobe D flip-flopjába tölti. A 0
  alacsonyra húzza az `NDSTRB` jelet, az 1 magasan hagyja vagy oda viszi vissza.
  Amíg az `NDSTRB` alacsony, a készenléti tároló törölve marad, ezért a
  7. állapotbit 0.
- A nyomtató alacsony `NACK` impulzusa magasra viszi vissza az `NDSTRB` jelet,
  így a CPU-nak nem kell lezárnia a strobe-ot.
- A `NACK` felfutó éle beállítja a készenléti tárolót, és a 7. állapotbit újra 1
  lesz. A reset is beállítja.

A nyomtatókezelő tehát a `0x01` portra írja a bájtot, majd törölt 7. bittel írja
a `0x06` portot (a módot és az amplitúdót megtartva), és a következő bájt előtt
megvárja a `0x59` 7. bitjét. Mivel a `0x06` port minden törölt 7. bitű írása
strobe-ot indít, a többi program beállítva hagyja a 7. bitet, amikor a videomódot
vagy az amplitúdót változtatja. Nyomtató nélkül semmi sem ad `NACK` impulzust,
így a készenléti bit az első strobe után feltehetően 0 marad; a könyv erről nem
ír.

## Bővítőrendszer

A TVC-nek négy logikai bővítőhelye van.

### I/O-ablakok

| Hely | I/O-tartomány | Kártyán belüli regiszter |
| ---: | --- | --- |
| 0 | `0x10-0x1F` | alsó nibble |
| 1 | `0x20-0x2F` | alsó nibble |
| 2 | `0x30-0x3F` | alsó nibble |
| 3 | `0x40-0x4F` | alsó nibble |

Minden hely 16 kártyán belüli portot kap. A hiányzó eszköz olvasása rendszerint
`0xFF`, az írás hatástalan.

### Memóriaablak

A `0xC000-0xDFFF` EXT ablakban egyszerre csak egy kártya látszik. A `0x03` port
6-7. bitje választ a 0-3. hely közül. A `0xE000-0xFFFF` fél továbbra is
EXTH ROM.

### A csatlakozó jelei

Minden csatlakozón ott van a teljes címbusz, a pufferelt adatbusz, a pufferelt
vezérlőjelek, a reset és az órajelek, valamint az alábbi helyenkénti jelek (a
lábkiosztás a [Bővítőhelyek](#bővítőhelyek-10) részben van):

| Jel | Jelentése a kártya számára |
| --- | --- |
| `NSLOTn` | I/O-kiválasztás a hely 16 portjára; az alsó címbiteket a kártya dekódolja |
| `NEXPn` | memóriakiválasztás a `0xC000-0xDFFF` tartományra, amíg a 3. lap az EXT-et képezi le, és a `0x03` port 6-7. bitje ezt a helyet választja |
| `IDNA`, `IDNB` | a két azonosítóbit, amely a `0x5A`/`0x5E` porton olvasható |
| `INTn` | megszakításkérés, a `0x59`/`0x5D` 0-3. bitjén látszik |
| `NCLRINTn` | impulzus az alaplapról, amikor a program a hely `0x58-0x5B` portját írja |
| `NINT`, `NWAIT`, `NBUSRQ` | a CPU saját bemenetei, minden helyre kivezetve |
| `NNMI` | nem maszkolható megszakításkérés |
| `NSLOWEXP` | várakozó állapot kérése utasításlehíváskor (32K/64K alaplap; lásd [Várakozás utasításlehíváskor](#várakozás-utasításlehíváskor-a-32k-és-64k-alaplapon)) |
| `NPHANTOM` | alacsony szintje letiltja a lapdekódert, így az alaplap ROM-ja, RAM-ja, videó-RAM-ja, a programmodul és az EXT sem válaszol; olvasáskor az adó-vevő a kártya `BD` jeleit adja át a CPU-nak. A dekóder az A14/A15 vonalak alacsony `NBMREQ` alatt tárolt értékét használja. Egyetlen gyári kártya sem él vele (HBA 1. és 3. rajzlap; hardverkönyv, memórialapozás) |

A portkiosztás helyfüggő: ugyanaz a kártya a 0. helyen a `0x11`, az 1. helyen a
`0x21` porton válaszol. A kártya firmware-ének ezért ki kell derítenie, hol van.

### Buszkérés kártyáról

A kártya az `NBUSRQ` jellel átveheti a buszt. A busz átadásakor a CPU és az
alaplap többi része közötti cím-, vezérlő- és adatpuffer is lebeg, így a kártya
hajtja meg a pufferelt címbuszt, valamint az `NBMREQ`, `NBRD` és `NBWR` jelet.
Egy általános DMA-vezérlőnek ez nem elég (HBA és HBA-2 kapcsolási rajz, 1., 3.
és 4. lap):

- A lapozóbitek a pufferelt A14/A15-ből, a RAS/CAS az `NBMREQ` jelből és a
  szabadon futó órajelből jön, ezért a felhasználói RAM címzése és időzítése
  helyes.
- A felhasználói RAM adatbemenetei viszont a CPU közvetlen adatbuszán vannak, a
  letiltott adó-vevő mögött, és a RAM írásengedélyezése a CPU saját `/WR`
  jeléből jön. A kártya nem tudja írni a felhasználói RAM-ot.
- A rendszer-ROM, a programmodul és az EXT kiválasztásához a CPU saját `/MREQ`
  jele is kell, így a kártya ezeket sem tudja olvasni.
- Amíg a CPU elengedve tartja a buszt, a DRAM frissítése szünetel.

### Megszakítások és azonosítás

Minden helynek egy aktív alacsony állapot-/megszakításbitje van a
`0x59`/`0x5D` porton. A `0x58`/`0x59`/`0x5A`/`0x5B` írása a 0./1./2./3. helyet
vezérli: a beállított 7. bit engedélyezi a hely kérését, a törölt letiltja és
törli. A BASIC 1.2 rendszer-ROM megszakításkezelője csak a kiszolgálást kérő
helyek portjára ír: `0x80`-at, ha a `0x0B1F` címen lévő IRQ-STAT maszk
engedélyezi a helyet, és `0x00`-t, ha nem. Ezután minden kérő kártya
megszakításvektorát meghívja, akár engedélyezett, akár nem.
A `0x5A`/`0x5E` port az I/O-térképnél leírt kétbites kártyatípusokat adja.

### Hogyan ismeri fel az operációs rendszer a kártyákat

A BASIC 1.2 rendszer-ROM (EXT bank, a kommentált listában `F050`-`F13A`)
rendszerindításkor keresi meg a kártyákat:

1. Beolvassa a `0x5A` portot, majd minden helynél a `0x03` porttal kiválasztja a
   hely IOMEM területét, és kitölt egy 0x30 bájtos kártyatábla-bejegyzést a
   `0x0040 + hely * 0x30` címen (`0x0040`, `0x0070`, `0x00A0`, `0x00D0`, az
   U0-ban).
2. A `00`/`01`/`10` azonosító a beépített `RS232`/`VGB`/`DISK` nevet adja, a
   kártya memóriájának olvasása nélkül. A `11` azonosítónál a ROM a `MOPS`
   szöveget keresi a `0xC000` címen; ha megtalálja, az utána álló,
   hosszbájttal kezdődő nevet a bejegyzésbe másolja, különben a bejegyzés
   `0xFF`-fel kezdődik (nincs kártya).
3. Az azonos nevű bejegyzések növekvő egységszámot kapnak a bejegyzés `+7`
   bájtjában.
4. Minden azonosított, nem soros kártyánál a ROM belapozza a kártyát, az `IX`-et
   a bejegyzés címére állítja, és a `0xFFF9` átjárón keresztül, `U0 U1 U2 EXT`
   lapkiosztással meghívja a `0xC00B` címen tárolt címet.

A `MOPS` ROM-fejléc szerkezete ezért rögzített:

| Cím | Tartalom |
| --- | --- |
| `0xC000` | `"MOPS"` |
| `0xC004` | névhossz, `4` |
| `0xC005` | 4 karakteres eszköznév |
| `0xC009` | szó, megszakítási rutin |
| `0xC00B` | szó, init rutin |
| `0xC00D` | a funkciók száma; nagyobb legyen a legnagyobb használt funkciószámnál |
| `0xC00E` | szavak, a 0., 1., ... funkció rutinjának címe |

A 0. funkció egyben a megszakítás belépési pontja: a bővítők
megszakításelosztója minden kérő helynél a `0xC00E` címen lévő vektort olvassa.
Az init rutin az `IX`-ből számolhatja ki a helyét:
`slot = ((IX & 0xF0) - 0x10) >> 6`, a portok kezdőcíme pedig
`0x10 + slot * 0x10`. A bejegyzés `+0x0F` bájtjától kezdődő részt az operációs
rendszer nem használja.

Az eszközműveletek az `RST 30H`-n keresztül jutnak el a kártyához. A
`0x0B00-0x0B07` (bemenet) és a `0x0B08-0x0B0F` (kimenet) címen lévő
osztályválasztó bájtok nevezik meg az egyes osztályok eszközét; a `0x80 | hely`
kártyát választ, így az 5-ös, kazettás osztályt a `0x0B05`/`0x0B0D` irányítja
át. A ROM ellenőrzi a helyet, belapozza a kártyát, a számlált táblázatból
kikeresi a kért rutint, és így hívja meg:

- `A` = a funkcióbájt (bemenetnél a 7. bit 1), a jelzőbitek az `OR A` szerint;
- `BC`, `DE` = a hívó értékei, a hívóhoz térnek vissza;
- `IX` = a hely kártyatábla-bejegyzése `+8` (`0x0048 + hely * 0x30`);
- `U0 U1 U2 EXT` lapkiosztás, így az U0 rendszerváltozói elérhetők.

A rutin `A`-ban állapotkódot ad vissza (siker esetén `0`). A tartományon kívüli
funkciószám `0xFF`-et ad, a hiányzó kártya pedig alapértékre állítja a
választóbájtot. A kazettás osztály rutinjai: 1 karakteres I/O (`C` = bájt), 2
blokkos I/O (`DE` cím, `BC` hossz; a következő címet és a hátralévő darabszámot
adja vissza), 3 bemenet megnyitása / kimenet létrehozása (`DE` = hosszbájttal
kezdődő név), 4 lezárás, 5 ellenőrzés. A kazettás rutinok a pufferelt fájl
jelzőjét a `0x0B6B`, a fájlvége jelzőt a `0x0B6E` címen tartják.

A kazettás rutinok állapotkódjai többek között: `0xE7` (olvasási hiba vagy
érvénytelen fejléc), `0xE8` (ellenőrzési eltérés), `0xE9` (nincs megnyitva
fájl), `0xEB` (már nyitva van) és `0xEC` (fájl vége). A VT-DOS a `0xA1` kódot
használja, ha nincs meg a fájl („File not found”), és a `0xAD` kódot a
megszakított lemezműveletre („Disk operation aborted”). A BASIC 1.2 az
ismeretlen rendszerkódokat `System error NNN` alakban írja ki, a `0xA1`
például `System error 161`.

A VT-DOS 1.2 nem nulladik helyről is működik: az 1. vagy 2. helyre tett HBF
kártyánál az adott hely portjain keresztül vezérli az FDC-t, és kilistázza a
lemez tartalmát.

## HBF floppyillesztő

A HBF kártya rendszerint a 0. helyen van, és a VT-DOS indítását támogatja.
Részei:

- 16 KiB ROM, négy 4 KiB-os lapra osztva;
- 4 KiB saját RAM;
- FD1793-kompatibilis floppyvezérlő;
- meghajtó- és oldalválasztó, valamint gyorsállapot-logika.

Az FD1793 parancsainak időzítése és állapotbitjei a vezérlő adatlapjából
vehetők. Az alábbiak a HBF-re jellemző bekötést írják le.

### A HBF memóriaablaka

Ha a HBF a kiválasztott EXT-kártya:

```text
0xC000-0xCFFF  a 16 KiB-os HBF ROM kiválasztott 4 KiB-os lapja
0xD000-0xDFFF  a HBF saját RAM-ja
```

A ROM írása hatástalan. A saját RAM írható és olvasható.

### A HBF I/O-regiszterei

A táblázat kártyán belüli eltolásokat ad meg. Ezekhez a hely kezdőcímét kell
hozzáadni, rendszerint `0x10`-et.

| Eltolás | Olvasás | Írás |
| ---: | --- | --- |
| 0 | FDC-állapot; a kártya és a vezérlő szabályai szerint nyugtázza/törli az INTRQ-t | FDC-parancs |
| 1 | FDC-sáv | FDC-sáv |
| 2 | FDC-szektor | FDC-szektor |
| 3 | FDC-adat; az átviteli kézfogás hat a DRQ-ra | FDC-adat |
| 4 | gyorsállapot: 7. bit DRQ, 0. bit INTRQ | HBF meghajtóparaméter-regiszter |
| 8 | nem meghatározott | HBF ROM-lapválasztó |

### Meghajtóparaméter-regiszter, a 4. eltolás írása

```text
7. bit    oldalválasztás
6. bit    motor be
5. bit    sűrűségvezérlés (DDEN)
4. bit    fejterhelés vezérlése
3-0. bit  meghajtóválasztás, DS3-DS0
```

### ROM-lapválasztó, a 8. eltolás írása

```text
5-4. bit = 00  0. ROM-lap
5-4. bit = 01  1. ROM-lap
5-4. bit = 10  2. ROM-lap
5-4. bit = 11  3. ROM-lap
```

## Csatlakozók

A lábkiosztások a TVC *Kezelési útmutatójából* származnak (műszaki adatok, 7.
fejezet, rajzok az 56. oldalon). A rajzok minden csatlakozót a házon kívülről
nézve mutatnak. Az `N` kezdetű jelnevek aktív alacsonyak. A `-` jelű lábak nem
használtak, és az útmutató tiltja a használatukat.

A hátlapon, az útmutató számozásával: antenna (2), RGB (4), kompozit videó (5),
két kazettacsatlakozó (6, 7), tápfeszültség (8), nyomtató (9), négy bővítőhely
kipattintható fedelek alatt (10), programmodul (11), valamint a bal és a jobb
botkormány csatlakozója (12, 13). A színkikapcsoló (3) és a RESET gomb (1) a
házon van.

### Antenna (2)

UHF 25-40. csatorna, PAL szín, a hangvivő a képvivő + 6,5 MHz-en (FM). A
színsegédvivő a színkikapcsolóval kikapcsolható.

### RGB kimenet (4)

Ötpólusú DIN aljzat:

| Láb | Jel |
| ---: | --- |
| 1 | kék |
| 2 | föld |
| 3 | vörös |
| 4 | kompozit szinkron |
| 5 | zöld |

Az R, G és B pozitív, 75 ohmos lezárással: a világos színeknél 1 V, a sötéteknél
0,6 V, feketénél 0 V. A szinkron 1,4 Vpp 75 ohmon, negatív.

### Kompozit videókimenet (5)

| Láb | Jel |
| ---: | --- |
| 1 (középső) | föld |
| 2 | kompozit videó |
| 3 | kompozit videó csatolókondenzátoron át |
| 4 | +12 V |
| 5 | hang, legfeljebb 1,1 Vpp |

A videójel 1 Vpp 75 ohmon, pozitív, negatív szinkronnal, kapcsolható PAL
színnel. Az egyenáramúan csatolt 2. lábon a feketeszint 75 ohmon körülbelül
+2 V.

### Kazetta (6, 7)

A két csatlakozón ugyanaz a kimenet és bemenet van; mindegyiknek saját
motorvonala van, így két magnó egymástól függetlenül vezérelhető.

| Láb | Jel |
| ---: | --- |
| 1 | kimenet, 200 mVpp |
| 2 | föld |
| 3 | bemenet, 0,8-5 Vpp |
| 4 | +5 V |
| 5 | motorvezérlés |

A motorvezérlés egy földelt emitteres tranzisztor kollektora (legfeljebb 30 V,
300 mA). Az útmutató figyelmeztet, hogy nem minden magnó távvezérlő bemenetéhez
felel meg, és relét javasol. Nem írja, hogy a `0x05` port melyik motorbitje
melyik csatlakozóhoz tartozik.

### Tápfeszültség (8)

| Lábak | Feszültség |
| --- | --- |
| 1, 2 | +5 V |
| 4, 5 | -12 V |
| 6, 7 | föld |
| 9, 10 | +12 V |

A 3. és a 8. láb nem szerepel a felsorolásban. Az 1-5. láb a felső, a 6-10. az
alsó sor.

### Nyomtató (9)

Kártyaél-csatlakozó. Az A oldal a forrasztási, a B oldal az alkatrészoldal.

| Láb | Jel |
| --- | --- |
| A1-A8 | D7-D0 (A1 = D7, A8 = D0) |
| A23 | NDSTRB |
| A25 | NACK |
| B1-B25 | föld |

Lásd: [Nyomtatóillesztő](#nyomtatóillesztő).

### Botkormány (12, 13)

Kilencpólusú csatlakozó, az 1-5. láb az alsó, a 6-9. a felső sorban:

| Láb | Jel |
| ---: | --- |
| 1 | fel |
| 2 | le |
| 3 | balra |
| 4 | jobbra |
| 5 | nem használt |
| 6 | tűz |
| 7 | nem használt |
| 8 | közös |
| 9 | gyorsítás vagy második tűzgomb |

Az útmutató szerint az egyedül játszó a jobb oldali csatlakozót (13) használja.
Az irányok és a gombok a billentyűzet 8. és 9. során keresztül olvashatók (lásd
[Billentyűzet](#billentyűzet)).

### Bővítőhelyek (10)

Mind a négy helyen ugyanolyan 2 x 43 pólusú kártyaél-csatlakozó van. Az `n`-re
végződő lábakon a hely saját jele van (0-3. hely), a többi közös.

| Láb | Jel | Láb | Jel |
| --- | --- | --- | --- |
| A01 | GND | B01 | GND |
| A02 | +5 V | B02 | +5 V |
| A03 | +12 V | B03 | +12 V |
| A04 | -12 V | B04 | -12 V |
| A05 | -5 V | B05 | -5 V |
| A06 | HSYNC | B06 | - |
| A07 | VSYNC | B07 | 3M125 |
| A08 | BORDER | B08 | - |
| A09 | - | B09 | LPEN |
| A10 | MUX | B10 | DEB |
| A11 | A3 | B11 | 6M25 |
| A12 | EC3 | B12 | A1 |
| A13 | EC1 | B13 | EC0 |
| A14 | EC2 | B14 | NEXTC |
| A15 | Tx/RxCLK | B15 | NPHANTOM |
| A16 | SOUND | B16 | - |
| A17 | - | B17 | BD0 |
| A18 | - | B18 | BD1 |
| A19 | - | B19 | BD2 |
| A20 | - | B20 | BD3 |
| A21 | - | B21 | BD4 |
| A22 | - | B22 | BD5 |
| A23 | - | B23 | BD6 |
| A24 | A15 | B24 | BD7 |
| A25 | A5 | B25 | A14 |
| A26 | A12 | B26 | A8 |
| A27 | A6 | B27 | A7 |
| A28 | A11 | B28 | A9 |
| A29 | A10 | B29 | A4 |
| A30 | A2 | B30 | A13 |
| A31 | A0 | B31 | NVIDLSB |
| A32 | NP3 | B32 | NEXP |
| A33 | NBUSRQ | B33 | - |
| A34 | NSLOWEXP | B34 | NP2 |
| A35 | NRESET | B35 | NCLRINTn |
| A36 | NNMI | B36 | IDNA |
| A37 | NWAIT | B37 | INTn |
| A38 | NINT | B38 | IDNB |
| A39 | NSLOTn | B39 | NEXPn |
| A40 | NBIORQ | B40 | NBMI (így nyomtatva; valószínűleg NBM1) |
| A41 | BO (így nyomtatva; valószínűleg B0) | B41 | BRES |
| A42 | NBMREQ | B42 | NBWR |
| A43 | NBRFSH | B43 | NBRD |

A bővítőhelyek adatbusza a pufferelt BD0-BD7, a vezérlőjelek a pufferelt
`NBIORQ`, `NBMREQ`, `NBRD`, `NBWR` és `NBRFSH`.

A táblázat a kezelési útmutatót követi. Az alaplapok kapcsolási rajza néhány
lábnál eltér:

- A HBA alaplapon (32K, 64K) a B16 és az A17-A23 a CPU közvetlen adatbuszát, a
  D0-t és a D1-D7-et viszi. A kártya ne építsen rájuk: a HBA-2 bekötetlenül
  hagyja őket.
- A HBA-2 alaplapon (64K+) a B8 a `DMA`, az `NBUSAK` fordítottja (magas, amíg a
  CPU elengedte a buszt). A B5 (-5 V) és az A34 (`NSLOWEXP`) ott nincs bekötve.
- A helyenkénti `INTn`, `IDNA`, `IDNB`, `NCLRINTn`, `NEXPn` és `NSLOTn` helye
  igazoltan B37, B36, B38, B35, B39 és A39.

A helyenkénti jelek szerepét [A csatlakozó jelei](#a-csatlakozó-jelei) rész írja
le. A videóidőzítő jelek (HSYNC, VSYNC, BORDER, DEB, MUX, EC0-EC3, NVIDLSB) és a
`SOUND` lehetővé teszik, hogy egy kártya, például a videójáték-modul, belekeverjen
a képbe és a hangba; a kezelési útmutató nem részletezi őket.

### Programmodul (11)

A kezelési útmutató nem ad lábkiosztást a programmodul csatlakozójához. A
programmodul egy 16 KiB-os ROM, amelyet az `NCART` választ ki. A 32K és a 64K
alaplapon a `FAST` jellel várakozó állapotot kérhet utasításlehíváskor.

Az alaplap kapcsolási rajza (11. lap) 2 x 25 pólusú csatlakozót mutat. A B oldal
az alsó, az A oldal a felső sor, a 25. láb a gép eleje felé van.

| Láb | Jel | Láb | Jel |
| --- | --- | --- | --- |
| B1-B8 | föld | A1 | A3 |
| B9 | - | A2 | A1 |
| B10-B17 | +5 V | A3 | D7 |
| B18-B22 | - | A4-A10 | D0-D6 |
| B23 | `NCART` | A11-A13 | - |
| B24 | `NRD` (HBA: közvetlenül a CPU-tól; HBA-2: pufferelt) | A14 | A5 |
| B25 | `FAST` (csak HBA) | A15 | A8 |
| | | A16 | A12 |
| | | A17 | A7 |
| | | A18 | A6 |
| | | A19 | A9 |
| | | A20 | A11 |
| | | A21 | A4 |
| | | A22 | A10 |
| | | A23 | A13 |
| | | A24 | A2 |
| | | A25 | A0 |

A címvonalak a pufferelt A0-A13. Az adatvonalak a HBA-n a CPU közvetlen
adatbuszára, a HBA-2-n a pufferelt BD0-BD7-re csatlakoznak. Írójel,
I/O-kiválasztás és `NMREQ` nincs: az `NCART` már tartalmazza az `NMREQ` jelet.

## A CAS kazettaformátum

Ez a rész a TVC elterjedt `.cas` archiválási formátumát és a régi átalakító
program hullámformáját írja le. Ez adathordozó-ábrázolás, nem regiszterszintű
hardverkövetelmény.

A formátum a VT-DOS saját lemezes fájlformátuma, nem kazettafelvétel. Ha a BASIC
`SAVE`, `OPEN OUTPUT` vagy `LOAD`/`OPEN` utasítása `.CAS` kiterjesztésű fájlt
érint, a VT-DOS 1.2 a 128 bájtos tárolóblokkot írja vagy olvassa, a fájl többi
részét pedig kazettás bájtsorozatként adja át a kazettás rutinoknak. A `.cas`
fájlban ezért nincs fájlnév, szektorkeret, CRC és vezetőhang; ezeket a
szalagra író átalakító állítja elő újra.

### A tároló felépítése

A szokásos CAS fájl egy 144 bájtos fejlécből és a hasznos adatból áll:

```text
0x000-0x07F eltolás  128 bájtos tárolóblokk (VT-DOS)
0x080-0x08F eltolás  16 bájtos programfejléc (a kazettás fejlécblokk mezői)
0x090... eltolás     hasznos adat
```

A tárolóblokk mezői:

```text
0x000      fájlfajta: 0x11 nem pufferelt, 0x01 pufferelt
0x001      0x00
0x002-003  a fájl hossza egész 128 bájtos rekordokban, little-endian
0x004      az utolsó, csonka rekord bájtjainak száma (0x00-0x7F)
0x005-07F  0x00
```

A fájlhossz a teljes fájlra vonatkozik, a tárolóblokkal együtt:

```text
fájlméret    = rekordok_száma * 128 + utolsó_rekord_bájtjai
hasznos_adat = fájlméret - 144
```

A VT-DOS 1.2 így viselkedik (a HBF lemez-ROM 0. lapja: a megnyitás a 3. funkció
a `C35BH` címen, a tároló ellenőrzése a `C415H` után van; a lezárás a
`C56DH-C5B0H` címen írja a tárolót):

- Bemenet megnyitásakor beolvassa az első 128 bájtot, és `E7H` hibával
  elutasítja a fájlt, ha a `0x000` bájt nem `11H` vagy `01H`. A `0x004` bájtban
  a `80H` értéket egy további teljes rekordként elfogadja.
- Belül 256 bájtos, a kazettáséhoz hasonló szektorokban követi az adatot. A
  rekordszámot megfelezi szektorszámmá, a páratlan rekord pedig `80H`-t ad az
  utolsó szektor bájtszámához.
- Kimenet lezárásakor újraírja a fájl elején a tárolóblokkot: a `0x000` bájt
  `11H`, a rekordszámot és az utolsó rekord bájtjait a szektorszámából számolja
  vissza, a többi nulla. Pufferelt fájlnál is `11H`-t ír.

A 128 bájtos rekordokban és egy utolsórekord-bájtszámban mért fájlhossz a CP/M
szokását követi. A CP/M 2.2 csak 128 bájtos rekordokban tartja nyilván a
fájlméretet, a CP/M 3 pedig egy nem kötelező utolsórekord-bájtszámot ad a
könyvtárbejegyzéshez. A VT-DOS FAT jellegű lemeze eleve bájtra pontosan tárolja
a méretet, ott tehát a rekordszám fölösleges. Ez arra utal, hogy a tároló a TVC
lemezes történetének UPM/CP/M ágából származik, de ezt eddig semmi sem
erősítette meg.

A bájtok a legalsó bittel kezdve kerülnek sorra.

### A ROM írási időzítése

A BASIC 1.2 ROM a kazettajelet a hangidőzítővel időzíti (lásd
[Hang és időzítő](#hang-és-időzítő)), nem utasításciklusokkal. Az `F972H` címen
lévő blokkíró letiltja a többi megszakítást, a `0x0038` kezelőt egy `RET`
utasításra cseréli, az osztó felső nibble-jét `0xF`-re állítja, és engedélyezi
az időzítő megszakítását. Ezután minden félperiódus:

```text
FA6D  EI
FA6E  HALT            ; várakozás az időzítő megszakítására
FA6F  OUT (50H),A     ; a kazettakimenet átbillentése
FA71  EX AF,AF'
FA72  OUT (04H),A     ; az osztó alsó bájtja a következő félperiódushoz
FA74  IN A,(5BH)      ; az osztó újraindítása
```

Egy félperiódus a betöltött osztóhoz tartozó időzítő-periódus, plusz a
megszakítástól az újraindításig tartó állandó út. Ez a megszakítás nyugtázása, a
`0x0038` címen lévő `RET`, az `OUT (50H)`, az `EX AF,AF'`, az `OUT (04H)` és az
`IN (5BH)` az I/O-ciklusáig, az rtvc-ben körülbelül 60 ciklus:

```text
félperiódus = 16 * (4096 - n) + többlet,   n = 0xF00 | alsó_bájt
```

Az alsó bájtok az `FAF3H` címen lévő táblázatban vannak:

| Jel | Táblázat | Alsó bájt | `16 * (4096 - n)` | Mért félperiódus |
| --- | --- | ---: | ---: | ---: |
| vezetőhang | `FAF3H` | `D6H` | 672 ciklus | 731-732 ciklus (ritkán 734) |
| 1-es adatbit | `FAF4H` | `DEH` | 544 ciklus | 603-606 ciklus |
| 0-s adatbit | `FAF5H` | `CEH` | 800 ciklus | 859-862 ciklus |
| szinkron | `FAF6H` | `BCH` | 1088 ciklus | 1148-1150 ciklus |

A mért értékek egy rtvc-ben futtatott `SAVE` minden `OUT (50H)` utasításának
ciklusnaplójából származnak. A többlet a `HALT` utáni megszakítási késleltetéssel
néhány ciklust ingadozik; a MAME TVC-kazettaformátuma állandó 62-vel számol. A
periódus mindkét fele ugyanazt az osztót használja, így egy bit a saját
hosszának egy teljes periódusa. Egy bájt nyolc periódus, a legalsó bittel
kezdve.

Minden blokk így íródik:

- **Motorindítási késleltetés:** a motor bekapcsolása után egy `BC = 0` ciklus,
  jel nélkül. A motort bekapcsoló írástól az első vezetőhang-élig mérve
  körülbelül 3 269 000 ciklus, azaz 1,05 s. A motor a blokk utolsó éle után
  körülbelül 800 ciklussal áll le.
- **Vezetőhang:** `C` × 256 periódus; fejlécblokknál `C = 40` (10 240 periódus),
  adatblokknál `C = 20` (5120 periódus).
- **Szinkron:** egy szinkron hosszúságú periódus.
- **Bájtok:** a [Fejlécblokk](#fejlécblokk) és az
  [Adatblokk és szektorok](#adatblokk-és-szektorok) részben felsoroltak szerint.
- **Lezárás:** öt vezetőhang-periódus.

A `0x0B6F` címen lévő `MUDDLE` CRC-kezdőérték a fájl megnyitásakor és
lezárásakor törlődik, ezért a CRC nulláról indul.

### A régi átalakító impulzushosszai

A régi, 44,1 kHz-es `cas2wav` átalakító egész mintaszámú félperiódusokat használ
(9, 17, 11 és 8 minta). 3,125 MHz-es CPU-időalapon ezek:

| Jel | Magas fél | Alacsony fél | Periódus |
| --- | ---: | ---: | ---: |
| vezetőhang | 638 ciklus | 638 ciklus | 1276 ciklus |
| szinkron | 1205 ciklus | 1205 ciklus | 2410 ciklus |
| 0-s adatbit | 779 ciklus | 779 ciklus | 1558 ciklus |
| 1-es adatbit | 567 ciklus | 567 ciklus | 1134 ciklus |

Ezek eltérnek a ROM fenti időzítésétől: a vezetőhang és a bitek rövidebbek, a
szinkron hosszabb. Az így készült szalagok azért mégis betöltődnek, mert az
olvasó alkalmazkodik (lásd lejjebb).

A régi átalakító „névleges másodpercnyi” csendje 44,1 kHz-en 22 052 minta, azaz
körülbelül 0,5 s (3,125 MHz-en 1 562 630 ciklus), nem egy teljes másodperc. Az
alábbi szünetek ilyen névleges másodpercben értendők: két névleges másodperc
körülbelül 1 s, egy pedig 0,5 s.

A BASIC 1.2 ROM olvasója nem rögzített küszöböket használ, hanem a felvétel
sebességéhez igazodik. 1024 egymást követő vezetőhang-periódust vár, amelyek
néhány számlálólépésen belül egyeznek a saját átlagukkal, és ez az átlag lesz a
bitek küszöbe: a vezetőhangnál rövidebb periódus 1, a hosszabb 0. Ezután külön
méri a vezetőhang két félperiódusát, és az ezeknél egyértelműen hosszabb
félperiódust tekinti szinkronnak. Az egyenletes időzítésű jel ezért akkor is
betöltődik, ha valamivel gyorsabb vagy lassabb a ROM saját időzítésénél.

### CRC

A kazettaformátum bitenként számolt 16 bites CRC-t használ:

```text
crc = 0

minden adatbitre:
    carry = ((((crc >> 8) & 0xFF) XOR (bit ? 0x80 : 0x00)) & 0x80) != 0
    ha carry: crc = crc XOR 0x0810
    crc = (crc << 1) & 0xFFFF
    ha carry: crc = crc OR 1
```

### Fejlécblokk

```text
2 névleges másodperc csend (kb. 1 s)
10 240 vezetőhang-impulzus
1 szinkronimpulzus
0x00, a CRC-be nem számít bele
CRC törlése
0x6A kezdőbájt
0xFF a fejlécblokk típusa
0x11 nem pufferelt jelző
0x00 írásvédelmi jelző
0x01 szektorszám (darab)
0x00 a szektor sorszáma
a fejlécszektor bájtjainak száma
a fájlnév hossza
fájlnév, legfeljebb 16 bájt
0x00 kitöltés
fájltípus
a hasznos adat hossza, little-endian
autostart bájt
10 kitöltő bájt
változat
utolsó szektor jelző
CRC, little-endian
5 vezetőhang-impulzus
```

A `0x00` kitöltéstől a változatbájtig tartó 16 bájt a CAS `0x080-0x08F`
programadatainak felel meg: a `0x080` a kitöltés, a `0x081` a fájltípus, a
`0x082-0x083` a hasznos adat hossza, a `0x084` az autostart bájt. A régi
átalakító a `0x084` átmásolása helyett nullát ír az autostart mezőbe; aki a
meglévő WAV fájlokkal pontos egyezésre törekszik, számoljon ezzel.

### Adatblokk és szektorok

```text
1 névleges másodperc csend (kb. 0,5 s)
5120 vezetőhang-impulzus
1 szinkronimpulzus
0x00, a CRC-be nem számít bele
CRC törlése
0x6A kezdőbájt
0x00 az adatblokk típusa
0x11 nem pufferelt jelző
0x00 írásvédelmi jelző
szektorok száma
```

Ezután minden szektor:

```text
a szektor sorszáma
méretbájt: a 0 jelentése 256 bájt, egyébként az utolsó szektor pontos mérete
hasznos adat
fájlvége jelző: 0xFF a fájl utolsó blokkjának utolsó szektorán, egyébként 0x00
CRC, little-endian
```

A ROM a blokk utolsó szektora után az `EOF_FLAG` (`0x0E2B`) értékét, a többi után
`0x00`-t ír. A `CAS_CLOSE_OUT` az utolsó blokk írása előtt `0xFF`-re állítja,
tehát a jelző a fájl végét jelöli, nem a csonka szektort. A régi átalakító
ehelyett minden teljes szektor után `0x00`-t, a csonka után `0xFF`-et ír, ami
eltérést ad, ha a hasznos adat 256 bájt többszöröse.

Az 1. szektor az adatblokk fejlécétől folytatja a CRC-t. Minden későbbi szektor
előtt a CRC törlődik. A jelsorozat öt vezetőhang-impulzussal és két névleges
másodperc (kb. 1 s) csenddel zárul.

### Fájlok és blokkok

A kazettás fájlkezelő réteg (BASIC 1.2 `TVC12_D7`, `CAS_CREATE_WRITE`,
`CAS_CHOUT`, `CAS_BKOUT`, `CAS_WRITE_PHYSICAL_BLOCK`) dönti el, mi kerül a
blokkokba. Minden blokknak saját motorindítása, vezetőhangja és lezárása van,
és azonos a felépítése: `00H`, `6AH`, blokktípus, fájltípus, védelem,
szektorszám, majd a szektorok.

- **Fejlécblokk** (típusa `FFH`, 10 240 vezetőhang-periódus): egyetlen, 0
  sorszámú szektor. Tartalma a számlált fájlnév (hosszbájt, majd legfeljebb 16
  nagybetűsített karakter), utána pedig mindaz, amit a program az első blokkos
  kimenet előtt karakterenként írt ki.
- **Nem pufferelt fájl** (fájltípusa `11H`): a BASIC `SAVE` karakterenként írja
  ki a 16 bájtos programfejlécet, így a fejlécszektor a névből és ebből a 16
  bájtból áll; utána egyetlen blokkos kimenet írja a hasznos adatot egyetlen
  adatblokkba (5120 vezetőhang-periódus), szektoronként 256 bájttal, 1-től
  számozott szektorokkal. Ez a [Fejlécblokk](#fejlécblokk) és az
  [Adatblokk és szektorok](#adatblokk-és-szektorok) részben leírt felépítés.
- **Pufferelt fájl** (fájltípusa `01H`, `OPEN OUTPUT` nyitja meg, amely beállítja
  a `CAS_BUFFER`, `0B6BH` jelzőt): az első kiírt karakter azonnal kiírja a csak
  a nevet tartalmazó fejlécblokkot. A karakterek ezután egy 256 bájtos pufferbe
  gyűlnek, amely **egyetlen szektoros** adatblokként íródik ki, amikor a
  következő karakter megérkezik, vagy a `CLOSE` hatására. A szektorok sorszáma
  blokkról blokkra folytatódik (1, 2, 3, ...; a `0E31H` címen lévő számláló egy
  bájtos, és körbefordul). Az utolsó blokk szektorának zárójelzője `FFH`; a 256
  többszörösével egyező hosszú fájl teljes szektorral végződik, nem üressel. Az
  adat nélkül lezárt fájl egyetlen fejlécblokk `FFH` zárójelzővel.

Minden szektor CRC-je a szektorra vonatkozik, az elsőé a blokk mezőire is a
`6AH`-tól kezdve; a kezdőérték a `MUDDLE` (`0B6FH`), amely megnyitás vagy
lezárás után nulla. Pufferelt fájlnál a blokkok között megáll a motor, ezért a
szünetek attól függnek, milyen gyorsan ír a program.

Az rtvc-ben mérve: az `OPEN OUTPUT "DATA"`, 300 karakter, `CLOSE OUTPUT` egy
fejlécblokkot ad, amelynek szektora `04H "DATA"`, egy adatblokkot az 1.
szektorral (256 bájt, zárójelző `00H`), és egyet a 2. szektorral (44 bájt,
zárójelző `FFH`); mindhárom fájltípusa `01H`. A `10 PRINT 1` program
`SAVE "S"` mentése egy 18 bájtos fejlécszektort (`01H "S"` és a programfejléc)
és egy adatblokkot ad az 1. szektorral (8 bájt, zárójelző `FFH`), `11H`
fájltípussal.

A `.cas` fájl azokat a bájtokat tartalmazza, amelyeket a fájl blokkjai a fejléc
neve után hordoznak: nem pufferelt fájlnál a 16 bájtos programfejlécet és a
hasznos adatot, pufferelt fájlnál az adatot. A fájltípust a tárolóblokk őrzi
(lásd [A tároló felépítése](#a-tároló-felépítése)).

### TZX-ábrázolás

A TVC-szalag TZX 1.20 fájlként is tárolható, ahogy a CPC `.cdt` fájljai. A TZX
mindent 3,5 MHz-es T-állapotokban mér, ami a TVC 3,125 MHz-es ciklusainak
1,12-szerese, és a vezetőhang impulzusait félperiódusonként számolja. Minden
TVC-blokkból ez lesz:

1. egy 1046 ms-os szünetblokk (`20H`), a motorindítási késleltetés (a 0 szünet
   azt jelentené, hogy „állítsd le a szalagot”);
2. egy turbósebességű adatblokk (`11H`) az alábbi értékekkel, benne a blokk
   bájtjaival a szinkron utáni `00H`-tól az utolsó CRC-ig, az utolsó bájtban 8
   használt bittel és 0 szünettel;
3. egy tisztahang-blokk (`12H`), 10 darab 819 T-állapotos impulzussal: ez az öt
   lezáró periódus.

| A turbóblokk mezője | T-állapot (3,5 MHz) | TVC (3,125 MHz-es ciklus) |
| --- | ---: | ---: |
| vezetőhang-impulzus | 819 | félperiódus: 731,5 |
| első és második szinkronimpulzus | 1287 | félperiódus: 1149 |
| 0-s bit impulzusa | 964 | félperiódus: 860,5 |
| 1-es bit impulzusa | 677 | félperiódus: 604,5 |
| vezetőhang-impulzusok, fejlécblokk | 20 480 | 10 240 periódus |
| vezetőhang-impulzusok, adatblokk | 10 240 | 5120 periódus |

Az értékek a ROM mért írási időzítéséből származnak (lásd
[A ROM írási időzítése](#a-rom-írási-időzítése)); az átszámítás hibája 0,1 %
alatt van. A TZX a legfelső, a TVC a legalsó bitet küldi először, ezért minden
bájt fordított bitsorrenddel tárolódik. A TZX-ben nincs hardvertípus-bejegyzés a
TVC-hez, így `33H` blokk nem kell. A ROM olvasója periódusokat mér, nem
szinteket, ezért a polaritás tetszőleges.

## Nyers DSK lemezképek

A TVC DOS lemezképei rendszerint egyszerű, egymás utáni szektorokból állnak. A
geometria egy FAT12-kompatibilis rendszerindító szektorból olvasható ki:

```text
11-12. eltolás  bájt szektoronként
19-20. eltolás  a szektorok száma összesen
21. eltolás     adathordozó-leíró (`F8`: 360 KiB, `F9`: 720 KiB)
24-25. eltolás  szektor sávonként
26-27. eltolás  a fejek száma
```

Nullától számozott sávval és oldallal, egytől számozott szektorral:

```text
bájteltolás =
    (sáv * szektor_sávonként * fejek
     + oldal * szektor_sávonként
     + szektor - 1)
    * bájt_szektoronként
```

A HBF/FD1793 illesztő ettől még vezérlőszintű átvitelt végez; az egyszerű
lemezkép értelmezése az emulátor tárolási döntése.

## A rendszer-ROM elhelyezése

A logikai ROM-bankok:

| Bank | Méret | Láthatósága a CPU számára |
| --- | ---: | --- |
| SYS | 16 KiB | minden lapon, amely a SYS-t választja |
| CART | 16 KiB | a 0. vagy a 3. lapon, ha ki van választva |
| EXTH | 8 KiB | `0xE000-0xFFFF`, ha a 3. lap az EXT-et választja |

Az elterjedt ROM-fájlnevek, csak az elhelyezés tisztázására:

| Firmware | Elhelyezés |
| --- | --- |
| `TVC12_D4.64K` | a SYS alsó 16 KiB-os képe |
| `TVC12_D3.64K` | a SYS felső 8 KiB-os része, a bank `0x2000` eltolásán |
| `TVC12_D7.64K` | EXTH |
| `TVC22_D6.64K` | a SYS alsó 16 KiB-os képe |
| `TVC22_D4.64K` | a SYS felső 8 KiB-os része, a bank `0x2000` eltolásán |
| `TVC22_D7.64K` | EXTH |
| `VT-DOS12-DISK.ROM` | a HBF kártya ROM-ja |
| `VT-DOS12-CART.crt` | CART bank |

Ezek archiválási szokások, nem hardverazonosítók.

## Firmware

Ez a rész azt írja le, mit állít be a BASIC 1.2 rendszer-ROM: a rendszerindítás
menetét, az alapértelmezett megszakításkezelőt, az U0 RAM munkaterületét és azokat
a hívási szokásokat, amelyekre más programok építenek. A ROM kódjából készült, a
kommentált listák alapján: [TVC12_D4.64K.asm](../roms/TVC12_D4.64K.asm),
[TVC12_D3.64K.asm](../roms/TVC12_D3.64K.asm) és
[TVC12_D7.64K.asm](../roms/TVC12_D7.64K.asm). A címek a BASIC 1.2-re
vonatkoznak; a BASIC 2.2 nem volt ellenőrizve.

### A firmware által használt lapozási értékek

A firmware a `0x02` port néhány értékét használja. A 0-3. lap tartalma:

| Érték | 0. lap | 1. lap | 2. lap | 3. lap | Használat |
| --- | --- | --- | --- | --- | --- |
| `0x70` | U0 | U1 | U2 | SYS | a BASIC szokásos futási térképe |
| `0xF0` | U0 | U1 | U2 | EXT | bővítő ROM és kártyák |
| `0x50` | U0 | U1 | VID | SYS | videómemória elérése |
| `0x40` | SYS | U1 | VID | SYS | reset, futás a 0. lapról |
| `0xC0` | SYS | U1 | VID | EXT | reset, a bővítő ROM hívása |
| `0xD0` | U0 | U1 | VID | EXT | a bővítő ROM inicializálása |
| `0x80` | SYS | U1 | VID | U3 | az U3 memóriatesztje |
| `0x20` | SYS | U1 | U2 | CART | a programmodul ellenőrzése és indítása |

A firmware az aktuális értéket a `P_SAVE` változóban (U0 `0x0003`) tartja, mert a
`0x02` port nem olvasható vissza. A térképet megváltoztató, megszakítható
kódnak előbb a `P_SAVE`-et kell frissítenie: a megszakításkezelő ebből állítja
vissza a térképet.

A két felső ROM-fél ugyanazzal az átjáróval végződik, így a kód ugyanazon a címen
válthat a SYS és az EXT között:

```text
SYS FFF0H: PUSH AF / LD A,F0H / LD (0003H),A / OUT (02H),A / POP AF / JP (HL)
EXT FFF0H: PUSH AF / LD A,70H / LD (0003H),A / OUT (02H),A / POP AF / JP (HL)
FFF9H:     JP (HL)  (mindkét félben)
```

Az `FFF0H` hívása, ha a cél a `HL`-ben van, a másik ROM-félbe érkezik. Az
`FFF9H`-ra ugrás a térkép változtatása nélkül hívja a `HL` címét; a
kártyafelismerő kód ezzel lép be a kártya ROM-jába.

### A rendszerindítás menete

Resetkor a 0. lapon a SYS van, így a CPU a ROM-ban indul:

1. `0x0000`: `JP 0229H`. A kód végrehajtja a `DI` és az `IM 1` utasítást, majd
   belapozza az EXT-et, és meghívja a bővítő ROM épségvizsgálatát (EXT
   `F13DH`).
2. **Meleg vagy hideg.** A vizsgálat az U0 `0x0B23-0x0B40` címén lévő RAM-beli
   átjárókódot hasonlítja a ROM-beli mintájához. Az ép másolat azt jelenti, hogy
   a RAM túlélte a RESET-et. Ha a `WARM_FLAG` (U0 `0x0B21`) törölve van,
   `0xFF`-re áll, és melegindítás következik; ha már be van állítva, vagy a
   másolat hibás, a jelző törlődik, és hidegindítás jön. Bekapcsolás után a
   másolat szemét, ezért az első indítás mindig hideg.
3. **Mindkét ágon:** `0x50` térkép, a `0x60-0x63` palettaregiszterek feketére
   törlése, a CRTC beállítása az R15-től az R0-ig ([A firmware szokásos
   CRTC-beállítása](#a-firmware-szokásos-crtc-beállítása) értékeivel), és `0x80`
   írása a `0x06` portra (2 színű mód, 0 amplitúdó, inaktív nyomtató-strobe).
4. **Hideg ág, memóriateszt.** Minden 16 KiB-os lapot `0x55`-tel tölt fel,
   ellenőriz, `0xAA`-val tölt fel, ellenőriz, végül `0x00`-ra töröl:
   - Elsőként az U0-t. Ha az U0 hibás, a ROM végtelen ciklusban változó értéket
     ír a keretportra, így a keret villog.
   - Utána a videó-RAM, majd az U1 és az U2. A `HI_MEM` (U0 `0x0B19`) az utolsó
     jó címre áll: 64 KiB-nál `0xBFFF`, RAM-bővítő nélküli 32K gépen `0x7FFF`.
   - Végül az U3, a 3. lapra lapozva. Az eredmény az `U3_STAT` változóba (U0
     `0x0B1B`) kerül: `0x00` jó, `0xFF` hibás vagy hiányzik.
5. **Meleg ág.** RAM-tesztelés és -törlés nincs. A ROM egy 65 536 körös
   ciklusban vár, körülbelül fél másodpercig. Ha ebben az ablakban, vagy bármikor
   addig, amíg a BASIC újra nem törli a `WARM_FLAG`-et, második RESET jön, az
   beállítva találja a jelzőt, és hidegen indít. Ez a kezelési útmutatóban leírt
   „kétszeri RESET törli a memóriát” viselkedés.
6. **A bővítő ROM inicializálása** (EXT `F000H`, `0xD0` térkép, `SP = 0x16AC`):
   - 32 darab tízbájtos karaktermátrixot másol az U0 `0x0740` címére, és törli a
     következő 64-et (mindkét ágon, tehát a felhasználói karakterek a
     melegindítást sem élik túl);
   - az alapértelmezett eszközkiosztást a `0x0B00-0x0B0F`, az RST- és
     megszakításcsonkokat a `0x0030-0x003F`, az átjárókódot a `0x0B23-0x0B48`
     címre másolja (lásd [Az U0 munkaterülete](#az-u0-munkaterülete));
   - beállítja: `INT_DES = 0xFC`, `PORT06_MIRROR = 0x80`, `IRQ_STAT = 0x01`, a
     kitöltő verem alját pedig `0x0F10`-re;
   - megkeresi a bővítőkártyákat, és meghívja az init rutinjaikat (lásd
     [Hogyan ismeri fel az operációs rendszer a kártyákat](#hogyan-ismeri-fel-az-operációs-rendszer-a-kártyákat)).
7. **Hardver-reset a SYS-ben** (`C2D3H`): `0x03` port = 0, egy írás a `0x07`
   portra törli a kurzor/hang kérést, `0x00` a `0x58-0x5B` portokra letiltja és
   törli mind a négy bővítőhely megszakítását, fekete keret, `0x06` port =
   `0x80`. Ezután sorban a beépített eszközök inicializálása következik: videó
   (4 színű mód, alappaletta, törölt képernyő), billentyűzet, hang (nincs
   teendő), kazetta.
8. **A programmodul ellenőrzése** (`0x20` térkép): ha a programmodul a `MOPS`
   ASCII bájtokkal kezdődik, a ROM a modul `0xC004` címére ugrik (lásd
   [A programmodul automatikus indítása](#a-programmodul-automatikus-indítása)).
9. Egyébként `0x70` térkép, `P_SAVE = 0x70`, `EI`, és elindul a BASIC. A
   hidegindítás törli a BASIC munkaterületét a `0x1700` címtől, az RST 08H-18H
   csonkokat az U0 `0x0008-0x002E` címére másolja, és billentyűnyomásig a mozgó
   bejelentkező képet mutatja. A melegindítás ezt kihagyja, és rögtön a BASIC
   promptra megy, a program megtartásával. A BASIC ezután törli a
   `WARM_FLAG`-et.

Az alappaletta a 6. állapotbittől (a színkikapcsolótól) függ. Ha a 6. bit 1, a 4
színű paletta fekete, zöld, vörös, kék (`0x00`, `0x50`, `0x44`, `0x41`). Ha 0,
akkor fekete, fehér, zöld, vörös (`0x00`, `0x55`, `0x50`, `0x44`), amelyek
szürkeként is megkülönböztethetők. Ez arra utal, hogy a 6. bit a kapcsoló színes
állásában 1.

### Alapértelmezett megszakításkezelés

A firmware IM 1-ben fut, 50 Hz-es óraütése a CRTC kurzormegszakítása (lásd
[Megszakítási rendszer](#megszakítási-rendszer)). Szokásos futás közben a 0.
lapon az U0 van, így a `0x0038` RAM. A resetkor odamásolt csonk:

```text
0038H  PUSH AF
       LD A,70H        ; U0 U1 U2 SYS (a P_SAVE változatlan marad)
       OUT (02H),A
       JP C412H        ; IRQ_HANDLER a SYS-ben
```

A kezelő elmenti a `P_SAVE`-et és minden regisztert, az IX, az IY és a
másodlagos készletet is, majd:

1. a futása idejére `0xFF`-re állítja az `INT_FLAG`-et (U0 `0x0B20`);
2. növeli a 16 bites `TIME` számlálót (U0 `0x0B1D`);
3. újraírja a keretportot a `BORDER` változóból (U0 `0x0B4F`), így a közvetlenül
   a `0x00` portra írt keretszín csak a következő óraütésig marad meg;
4. olvassa a `0x59` portot, és a `0x07` írásával törli a kurzor/hang kérést;
5. ha a 4. bit aktív volt, meghívja minden olyan belső eszköz 0. funkcióját,
   amelynek bitje az `INT_DES`-ben (U0 `0x0B10`) 0:

   | `INT_DES` bit | Eszköz | 0. funkció |
   | ---: | --- | --- |
   | 0 | videó | semmi |
   | 1 | billentyűzet | mátrixolvasás, automatikus ismétlés, CTRL+ESC |
   | 2 | szerkesztő | a kurzor villogtatása; csak billentyűre váráskor engedélyezett |
   | 3 | hang | az időzített `SOUND` visszaszámlálása és leállítása |
   | 4-7 | 0-3. kártya | a kártya 0. funkciója, a bővítő ROM-on keresztül |

   A reset utáni `0xFC` érték a videót és a billentyűzetet engedélyezi;
6. a `0x59` 0-3. bitjén kiszolgálást kérő minden helynél `0x80`-at (vagy
   `0x00`-t, ha az `IRQ_STAT` nem engedélyezi azt a helyet) ír a hely
   `0x58-0x5B` portjára, majd meghívja a kártya megszakítási rutinját (lásd
   [Megszakítások és azonosítás](#megszakítások-és-azonosítás));
7. törli az `INT_FLAG`-et, visszaállítja a regisztereket, és a `0x0B41` címen
   lévő U0-beli záró részen át tér vissza:
   `LD (0003H),A / OUT (02H),A / POP AF / EI / RET`.

A kazettás rutinok betöltés és mentés idejére a saját kezelőjükre cserélik a
`0x0038` csonk első bájtját, az eredetit pedig az U0 `0x0BF2` címén tartják.

A firmware megszakítását futni hagyó programnak engedélyezett megszakítások
mellett mindig a 0. lapon kell hagynia az U0-t, épségben kell tartania a csonkot,
az átjárókat és a `0x0B49` alatti munkaterületet, a `P_SAVE`-nek pedig mindig az
aktuális térképet kell tartalmaznia.

### A programmodul automatikus indítása

A beépített eszközök inicializálása után a ROM a 3. lapra lapozza a
programmodult (`0x20` térkép: SYS, U1, U2, CART), és a `0xC000-0xC003` tartalmát
a `MOPS` szöveggel hasonlítja össze. Egyezéskor a `0xC004` címre ugrik, ilyen
állapotban:

- tiltott megszakítások és IM 1;
- a 0. lapon a SYS ROM, tehát a `0x0038` ROM, nem a firmware megszakításcsonkja;
- az U0 inicializálva van (kiosztás, átjárók, kártyatábla), de nincs belapozva;
- `SP = 0x16AC`, amely a 0. lapon lévő SYS miatt ROM-ra mutat, ezért a
  programmodulnak saját `SP`-t kell betöltenie, mielőtt bármit a verembe tesz;
- a BASIC nincs inicializálva.

A megszakítást használó programmodulnak előbb a 0. lapra kell lapoznia az U0-t,
vagy saját kezelőt kell hoznia. Ha az azonosító hiányzik, az indítás a BASIC-kel
folytatódik.

### Az U0 munkaterülete

Az U0 az a RAM-lap, amelyet a firmware a BASIC futása közben a 0. lapra lapoz. A
fő területek:

| Cím | Tartalom |
| --- | --- |
| `0x0003` | `P_SAVE`, a `0x02` port aktuális értéke |
| `0x0008-0x002E` | RST 08H, 10H, 18H csonkok és az `USRTAB` (`0x0021`), a BASIC másolja ide |
| `0x0030-0x0032` | `JP 0B23H`: az RST 30H rendszerhívás belépési pontja |
| `0x0038-0x003F` | megszakításcsonk (fent) |
| `0x0040-0x00FF` | bővítőkártya-tábla, helyenként `0x30` bájt |
| `0x0740-0x0AFF` | a `0x80-0xDF` kódú karakterek mátrixai, egyenként 10 bájt |
| `0x0B00-0x0B0F` | eszközkiosztási tábla (bemenet `0x0B00`, kimenet `0x0B08`) |
| `0x0B10-0x0B22` | megszakításmaszkok, porttükrök, `HI_MEM`, `TIME`, resetjelzők |
| `0x0B23-0x0B48` | RST 30H átjáró (`0x0B23`), a visszatérése (`0x0B37`), a megszakítás záró része (`0x0B41`) |
| `0x0B49-0x0BEF` | videó-, grafikus, billentyűzet-, hang- és soros változók |
| `0x0BF0-0x0E32` | kazettás változók és két 256 bájtos puffer |
| `0x0E48-0x0E96` | a szerkesztő és a kurzor állapota |
| `0x0EAC-0x16AB` | CPU-verem, a teteje `0x16AC` |
| `0x1700-0x19EE` | BASIC változók és pufferek |
| `0x19EF` | a BASIC program kezdete |

Fontosabb változók:

| Cím | Név | Jelentés |
| --- | --- | --- |
| `0x0B10` | `INT_DES` | az óraütésnél kiszolgált eszközök aktív alacsony maszkja (lásd fent) |
| `0x0B11` | `PORT03_MIRROR` | a `0x03` portra utoljára írt érték |
| `0x0B12` | `PORT05_MIRROR` | a `0x05` portra utoljára írt érték |
| `0x0B13` | `PORT06_MIRROR` | a `0x06` portra utoljára írt érték |
| `0x0B16` | `STOP_FLAG` | CTRL+ESC után `0xFF` |
| `0x0B19` | `HI_MEM` | a BASIC által használható legnagyobb RAM-cím |
| `0x0B1B` | `U3_STAT` | `0x00`, ha az U3 átment a memóriateszten |
| `0x0B1D` | `TIME` | 16 bites óraütés-számláló |
| `0x0B1F` | `IRQ_STAT` | a 2-5. bit engedélyezi a 0-3. hely kártyamegszakítását |
| `0x0B20` | `INT_FLAG` | `0xFF`, amíg a megszakításkezelő fut |
| `0x0B21` | `WARM_FLAG` | `0xFF` a melegindítástól addig, amíg a BASIC kész nincs |
| `0x0B22` | `COLD_FLAG` | a `0xFF` a következő resetet hidegindítássá teszi |
| `0x0B4F` | `BORDER` | minden óraütésnél újraírt keretérték |
| `0x0B73` | `COLOR_MODE` | `0`, `1`, `2`: 2, 4, 16 szín |

A `0x02`, `0x03`, `0x05` és `0x06` port nem olvasható, ezért a firmware tükröt
tart róluk. Az ezeket közvetlenül író program a tükröt is frissítse, különben a
következő firmware-hívás visszacsinálja a változást: például leállítja a
kazettamotort, vagy visszaállítja a videomódot.

### Rendszerhívások

Az `RST 30H`, utána egy funkcióbájttal, az operációs rendszert hívja:

```text
7. bit    1 = bemenet, 0 = kimenet
6-4. bit  osztály: 0 videó, 1 billentyűzet, 2 szerkesztő, 3 hang, 4 nyomtató,
          5 kazetta, 6 bővítőkártyák, 7 rendszermag
3-0. bit  a funkció száma
```

A paraméterek a `BC`-ben és a `DE`-ben mennek; az `A` az állapotot adja vissza,
siker esetén `0x00`-t. Az U0 `0x0B23` címén lévő átjáró elmenti a `P_SAVE`-et,
beállítja a `0x70` térképet, elosztja a hívást, és visszatéréskor visszaállítja a
hívó térképét, így a hívás minden olyan térképből működik, amelyben az U0 a 0.
lapon van. A 0-5. osztálynál a `0x0B00-0x0B0F` kiosztási tábla a 0-2. funkciót
(megszakítás, karakteres és blokkos I/O) másik osztályhoz vagy bővítőkártyához
irányíthatja. A kártyákhoz irányítást és a kazettás funkciókat a
[Hogyan ismeri fel az operációs rendszer a kártyákat](#hogyan-ismeri-fel-az-operációs-rendszer-a-kártyákat)
rész írja le.

Az `RST 08H`, `10H` és `18H` a BASIC hiba- és bájtkód-belépési pontja, és csak a
BASIC inicializálása után létezik.

### A firmware hangjai

A hang 3. funkciója, a `TONE_SET` (`RST 30H` / `0x33`, a `0xD961` címen) indít
hangot: a `DE` a 12 bites osztó (a BASIC `PITCH` értéke), a `C` 0-3. bitje a
hangerő, a `B` az időtartam az 50 Hz-es kurzormegszakítás óraütéseiben. Írja a
`0x06` portot (hangerő a 2-5. biten), a `0x05` portot (az osztó felső nibble-je,
a 4. bit beállítva, az 5. törölve, a 6-7. megtartva) és a `0x04` portot, a
másolatokat az U0 `0x0B13` és `0x0B12` címén tartja, az időtartamot az U0
`0x0BEF` címére teszi, a `SND_ACTIVE`-ot (U0 `0x0B14`) `0xFF`-re állítja, és
törli az `INT_DES` 3. bitjét. A 0 időtartam azonnal leállítja a hangot. A
hangeszköz 0. funkciója minden óraütésnél csökkenti a `0x0BEF` értékét; 0-nál
törli a `0x05` port 4. és 5. bitjét és a `SND_ACTIVE`-ot, és újra beállítja az
`INT_DES` 3. bitjét.

A `SND_IRQ` (U0 `0x0B15`) dönti el, mi legyen a még szóló hanggal. `0xFF`
esetén az új hang leváltja. Egyébként a `TONE_SET` addig vár, amíg a `0x0BEF`
értéke 2 vagy több, így a következő hang akkor indul, amikor egy óraütés van
hátra, és az a hang, amelyet másik követ, az időtartamánál egy óraütéssel
rövidebben szól. Az első hang két óraütés között indul, és az elsőnek egy részét
elveszíti. A BASIC `SOUND` az első hangjánál `0xFF`-re, minden `;` után 0-ra
állítja a `SND_IRQ`-t, ezért a
`SOUND PITCH 3349,DURATION 3;PITCH 3431,DURATION 1;PITCH 3503,DURATION 2;PITCH 3537,DURATION 3`
hangjai körülbelül 1,9, 0,2, 0,8 és 3 óraütésig szólnak (rtvc-ben mérve, BASIC
1.2). Az alapértékek, amelyek minden `SOUND` elején újra érvénybe lépnek:
`PITCH 3349`, `VOLUME 7` és `DURATION 50`; az egyszer megadott érték az utasítás
végéig érvényes.

## Minimális emulátormodell

Egy gyakorlatias első megvalósítás:

1. szabványos Z80-magot futtat 3,125 MHz-es logikai órajellel;
2. megvalósítja mind a négy 16 KiB-os memóriaablakot és mindkét
   lapozóregisztert;
3. a teljes, alsó bájton dekódolt I/O-térképet kezeli, a tükrözésekkel együtt;
4. két CPU T-állapotonként egy karakterórajellel lépteti az MC6845-öt;
5. alkalmazza a TVC VRAM-címátalakítását és a három képpont-sorosítást;
6. helyesen tárolja és nyugtázza az aktív alacsony közös megszakítást;
7. olvassa az aktív alacsony billentyűzetmátrixot;
8. az eltelt CPU-ciklusok alapján lépteti a hang és a kazetta állapotát;
9. megadja a hiányzó bővítők buszértékeit, és ha be van állítva, a HBF
   elérését.

Az egyszerre egész képkockát rajzoló megjelenítővel a szokásos programok
elindulnak, de a rasztereffektusokhoz és a kurzormegszakítás időzítéséhez a
CRTC-t a CPU-val összefésülve kell léptetni.

A fent leírt hardver gyakorlati következményei:

- A gazdagép munkája ütemezhető egész képkockákban, de a kurzormegszakítást és a
  képet az élő CRTC-regiszterekből kell származtatni, nem rögzített
  képkockahatárból vagy a firmware geometriájából.
- A kazettabemenet bitje a felvett impulzushatároknál változzon, ne a hangpuffer
  határainál, és a szalag álljon, amíg mindkét motorbit törölve van.
- A hangkimenetből el kell távolítani az egyenáramú összetevőt: a DAC szintje a
  váltakozó áramú csatolás előtt egypolaritású, az állandó amplitúdó tehát nem a
  hangszóró tartós kitérése.
- Digitális megjelenítő a sötét és a világos csatornaszintre a `0x99` és a
  `0xFF` értéket használhatja (0,6 és 1,0).

## Pontosságra érzékeny viselkedés

- A TVC 64K+ gépen a CPU által látott és a megjelenített videóbank független.
- A CRTC-portok a teljes `0x70-0x7F` tartományban tükröződnek.
- A szokásos képkocka-megszakítás forrása a CRTC kurzora, nem a VSYNC.
- A kurzor és a hangidőzítő egyetlen aktív alacsony kérésbiten osztozik, amelyet
  bármelyik forrás lefutó éle tárol el.
- A porthozzáférések az I/O gépi cikluson belül hatnak, nem az utasítás végén.
- A CPU videó-RAM-hozzáférései a CRTC karakterórajeléhez nyúlnak.
- A kazettabemenet és -kimenet átmenetei CPU-ciklusra érzékenyek.
- A `0x5B`/`0x5F` olvasása megváltoztatja a hangidőzítő fázisát.
- A `0x50-0x57` tartomány bármely olvasása vagy írása átbillenti a
  kazettakimenetet.
- Az EXT lap osztott: `0xE000` alatt a kártya memóriája, fölötte az EXTH ROM.
- Eredeti MC6845-ön: a VSYNC rögzített 16 sor; az R12-R13 csak írható; a HSYNC
  alatti R7-egyezés VS impulzus nélküli szellem-VSYNC-et ad; az R7 működés
  közbeni írása pedig fantom-VSYNC-et okozhat.
- Az új kezdőcím (R12-R13) csak a következő képkocka elején lép életbe, soha nem
  képkocka közben.
- Az ismeretlen vagy meg nem valósított hardverviselkedés maradjon láthatóan
  bizonytalannak jelölve, ne egyetlen emulátorból következtessük ki.

## Külső alkatrész-hivatkozások

- [Zilog Z80 CPU User Manual](https://www.zilog.com/docs/z80/um0080.pdf)
- A Motorola MC6845 adatlapja a CRTC számlálóinak és regisztereinek általános
  viselkedéséhez:
  [1977-es Advance Information](https://www.shot.org/mirrors/misc/mindcandydvd.com/pub/drivers/Motorola/mc6845.pdf)
  és egy [későbbi kiadás](https://cdn.hackaday.io/files/1670897148735776/6845.pdf)
- VileR, [CGA: the 6845 CRTC phantom VSYNC glitch](https://int10h.org/blog/2023/03/cga-6845-crtc-phantom-vsync-glitch/)
  és [More CRTC glitching: HD6845 vs. MC6845](https://int10h.org/blog/2023/04/more-crtc-glitching-hd6845-vs-mc6845/):
  az R7 átírásának mérései IBM CGA kártyákon, és jegyzetek a változatokról
- Stardot fórum, [6845 Quirks (and FPGA implementation)](https://stardot.org.uk/forums/viewtopic.php?f=3&t=22008):
  BBC Micro-eredmények a képkockavég tárolásáról, a kis R0-értékekről és az R1/R6
  szélső eseteiről; kapcsolódó tesztek: [tom-seddon/6845-tests](https://github.com/tom-seddon/6845-tests)
  és a [beebjit képernyőtesztjei](https://github.com/scarybeasts/beebjit/tree/master/test/display)
- Longshot / Logon System, *The Amstrad CPC CRTC Compendium* (v1.8, 2024.
  április, [PDF](https://www.cpcwiki.eu/imgs/4/4a/ACCC1.8-EN.pdf); v1.3, 2022.
  november, [archivált PDF](https://web.archive.org/web/20230220193942/http://logonsystem.fr/down/ACCC1.3-EN.pdf)):
  típusonként mért CRTC-viselkedés, az MC6845 a 2-es típus. A 10-21. fejezet
  tárgyalja a számlálókat, a szinkront, a display enable-t és a regiszterek
  olvasását. A v1.5 [szintén archiválva van](https://web.archive.org/web/20230531002502/http://logonsystem.fr/down/ACCC1.5-EN.pdf),
  de az archivált példány csonka.
- Grim, [The Mighty CRTC 6845](https://cpcrulez.fr/coding_grimware-the_mighty_crtc_6845.htm):
  az Amstrad CPC 0-4-es típusú CRTC-i, a regiszterek olvashatósága, az MA
  újratöltése, VSYNC-szélesség
- A Western Digital FD1793 adatlapja a floppyvezérlő általános parancsaihoz,
  időzítéséhez és állapotbitjeihez
- SN74LS123 adatlapok a K impulzusszélesség-tényezőhöz:
  [Motorola/ON Semi](https://zh.datasheetq.com/pdf-html/116847/Motorola/2page/SN74LS123.html)
  (0,45) és egy [régebbi lap](https://ee6131b.mit.edu/document/74ls123.pdf)
  (kb. 0,37)
- Az eredeti TVC hardverkézikönyvek és kapcsolási rajzok az elektromos
  részletekhez és a bővítőjelekhez

Ezt a leírást akkor kell frissíteni, ha a TVC valamely sajátos viselkedése
igazolást nyer vagy helyesbítésre szorul. Az alkatrészek általános leírása
maradjon az alkatrész-kézikönyvekben.
