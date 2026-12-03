# Errata – corrections to the printed book

The transcription in `kezelesiutmutato.md` corrects the obvious errors of the printed book listed below.
OCR errors are not listed here, only errors in the original print.

## Corrected

| pdf | printed | corrected | reason |
| --: | --- | --- | --- |
| 23 | viszszaírja | visszaírja | misspelling (triple s) |
| 30 | eltünnek | eltűnnek | missing double acute |
| 32 | 130 FOR C=0 TO 1:FOR R=0 TO 1:FOR B=0 TO 1 | 130 FOR G=0 TO 1:FOR R=0 TO 1:FOR B=0 TO 1 | line 140 uses G and line 190 closes NEXT B,R,G,L; loop variable C is never used and would leave G undefined |

## Possible errors, left as printed

| pdf | printed | suggestion | reason |
| --: | --- | --- | --- |
| 23 | LOG a 10-es alapú logaritmust | LOG a természetes alapú logaritmust | shown result .3076114408 equals ln(3^0.28) (0.28*1.0986), not log10 (0.1336) |
| 24 | 20 PRINT AT I,I;"TV COMPUTER" | 20 PRINT AT I,I:"TV COMPUTER" | TVC BASIC needs a colon after PRINT AT (book item 12, p.42; prose on same page says "AT I, I:"); screen listing shows a semicolon |
| 41 | frekvenciája 261,43 Hz | frekvenciája 261,46 Hz | the appendix note table gives 261.46 Hz for PITCH 3349 (195312.5 / 747) |
| 55 | A41 BO | A41 B0 | probably B0 (letter O vs digit 0); not confirmed from another source |
