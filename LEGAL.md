# Interoperability notice

VIbe is an independently created compatibility layer. Its purpose is to let a program that a person already has the right to use work with Windows, Direct3D 12 and PC hardware. This page says what it does and which law it was designed around. It is not legal advice, and no court or authority has reviewed this project.

## What VIbe does and does not contain

- It contains no title's program, shaders, pictures, sound or other assets. What belongs to a title is read from the player's own copy, on the player's own PC.
- It contains corrections of single graphics programs. They are written as differences: where to change something and what to put there, with a checksum to recognise the program by. Without the player's copy they make nothing.
- It contains no decryption code, no keys and no means of obtaining a title. It works only on files the player already has in readable form.
- What it makes on a PC (the PC program and the graphics programs, for either rendering method) is made from the player's owned copy, for that PC. It must never be shared with anyone.
- It does not connect a title to any online service. The launcher itself goes online for updates from its own repository, for the runtimes from their makers, and for the Mod Store.
- It contains no mods. The Mod Store reads a public list made by others and downloads a mod only when the player asks for it, from its creator's own releases. Mods belong to their creators, and the terms of a title's maker on mods apply to the player, who can read them with that maker.

## 17 U.S.C. § 1201(f), Reverse engineering

United States law has an exception for interoperability in the provision on circumventing technological protection. Paragraph (2) reads:

> Notwithstanding the provisions of subsections (a)(2) and (b), a person may develop and employ technological means to circumvent a technological measure, or to circumvent protection afforded by a technological measure, in order to enable the identification and analysis under paragraph (1), or for the purpose of enabling interoperability of an independently created computer program with other programs, if such means are necessary to achieve such interoperability, to the extent that doing so does not constitute infringement under this title.

Paragraph (4) defines the term:

> For purposes of this subsection, the term "interoperability" means the ability of computer programs to exchange information, and of such programs mutually to use the information which has been exchanged.

Source: <https://www.law.cornell.edu/uscode/text/17/1201>

How this project relates to it:

| The provision speaks of | VIbe |
|---|---|
| an independently created computer program | The layer is its own source code, published under the GPL-3.0-or-later. |
| the purpose of enabling interoperability | It answers the calls a program makes to a console's system and graphics, so that the program and Windows can exchange and use that information. |
| means that are necessary for it | It reads and translates what is needed to run on a PC. |
| no infringement | It ships no part of a title and requires a lawfully obtained copy. |

VIbe is not designed to circumvent a technological protection measure. The exception is named here because interoperability is the purpose of this project, and to the extent any part of its development or use were found to fall under § 1201, that is the purpose it serves. The exception does not permit copyright infringement, and it does not change other laws or a licence agreement that applies to you.

## What is asked of you

- Use only a copy you obtained lawfully and have the right to use.
- Do not share your copy, or anything VIbe made from it.
- Laws differ between countries. Check the ones that apply where you live.

This project is not affiliated with or endorsed by the maker of any title, console, graphics card or operating system. All names belong to their owners.
