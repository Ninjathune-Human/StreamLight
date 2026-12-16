# Notices de composants tiers

Le code de StreamLight est sous licence MIT (fichier `LICENSE`). L'application distribuée embarque les composants ci-dessous, qui gardent leur propre licence. Parce qu'elle contient des bibliothèques sous GPL-3.0, l'application installée, prise dans son ensemble, est distribuée selon les termes de la GPL-3.0.

## OBS Studio (GNU GPL, version 2 ou ultérieure)

L'installateur embarque les binaires officiels d'OBS Studio 32.1.2 (`obs.dll`, ses greffons et les bibliothèques livrées avec eux, dont FFmpeg), copiés sans modification depuis la publication officielle par `cargo obs-build`, dans le dossier `obs-runtime` de l'application.

- Source : https://github.com/obsproject/obs-studio/tree/32.1.2
- Licence : GNU General Public License, version 2 ou (au choix) toute version ultérieure ; texte dans `licences/GPL-2.0.txt`. Les bibliothèques livrées avec OBS ont leur licence indiquée dans les sources d'OBS et de ses dépendances (https://github.com/obsproject/obs-deps).

## Bibliothèques libobs pour Rust (GNU GPL, version 3)

L'exécutable de StreamLight contient, compilées, les crates `libobs` 6.0.1+32.1.0, `libobs-simple` 9.0.1+32.1.0 et `libobs-wrapper` 10.0.2+32.1.0.

- Source : https://github.com/libobs-rs/libobs-rs et https://crates.io/crates/libobs-wrapper
- Licence : GNU General Public License, version 3 ; texte dans `licences/GPL-3.0.txt`.

## Polices (SIL Open Font License 1.1)

La page de tchat de l'iPad embarque, en base64 dans `crates/chat-server/src/page.html`, un sous-ensemble latin d'Archivo (police variable, graisses 100 à 900), et la fenêtre principale le charge depuis le même paquet. Le paquet npm `@fontsource-variable/archivo` (version 5.3.1, licence `OFL-1.1`) fournit les fichiers. Inter et Fraunces ne sont plus embarquées dans l'interface (Fraunces reste un outil de développement des bannières et des thèmes).

- Archivo : Copyright 2020 The Archivo Project Authors (https://github.com/Omnibus-Type/Archivo)

Le rendu du tchat à l'antenne embarque aussi Archivo, graisses Regular et SemiBold (fichiers TTF complets de https://github.com/Omnibus-Type/Archivo, Copyright 2020 The Archivo Project Authors), dans `crates/chat-render/fonts/`, avec sa licence `OFL.txt` à côté (même SIL Open Font License 1.1).

Cette police est distribuée sous la SIL Open Font License, version 1.1, dont le texte suit (tel que fourni dans le fichier `LICENSE` du paquet).

```
-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```
