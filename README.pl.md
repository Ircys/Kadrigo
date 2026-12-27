![Kadrigo](docs/banner.pl.png)

[![Wersja](https://img.shields.io/github/v/release/Ircys/Kadrigo?label=wersja&color=f0a53a)](../../releases/latest)
[![Testy](https://img.shields.io/github/actions/workflow/status/Ircys/Kadrigo/windows.yml?branch=main&label=testy)](../../actions/workflows/windows.yml)
[![Licencja](https://img.shields.io/github/license/Ircys/Kadrigo?label=licencja&color=555)](LICENSE)
![Windows 10 i 11](https://img.shields.io/badge/Windows-10%20%7C%2011-555)

[English](README.md) · **Polski**

# Kadrigo: słowa kluczowe i metadane do zdjęć i filmów na stocki

Kadrigo to darmowa aplikacja na Windowsa, która pisze tytuły, opisy i słowa kluczowe do zdjęć i klipów 4K na stocki,
z pomocą AI lub bez niej. Wskazujesz folder, a dostajesz kopie plików z metadanymi w środku oraz pliki CSV dla Adobe Stock,
Shutterstocka i innych agencji mikrostockowych.

<a href="https://github.com/Ircys/Kadrigo/releases/latest/download/Kadrigo-setup.exe"><img src="docs/download.pl.png" height="56" alt="Pobierz na Windowsa"></a>

Open source, po polsku i po angielsku.

![Wybór folderu, opisanie sześciu plików i zapis](docs/demo.pl.gif)

<sub>Przykładowe pliki. Czekanie na AI jest skrócone.</sub>

**[Obejrzyj minutowy film](https://youtu.be/b76wdj0wFk8)** (napisy po angielsku) albo wejdź na [stronę Kadrigo](https://ircys.github.io/Kadrigo/pl/).

## Co potrafi

- **Opisuje zdjęcia i klipy 4K z pomocą AI**, ale możesz też wpisać wszystko ręcznie
- **Nie rusza oryginałów.** Opisy trafiają do kopii
- **Przygotowuje pliki CSV** i sprawdza, czy pliki spełniają wymagania 9 agencji
- **Wyłapuje problemy przed agencją:** marki, osoby, nieostre ujęcia i ujęcia prawie takie same
- **Zmienia wiele plików naraz:** słowa kluczowe, miejsca, licencje, Twoje własne szablony
- **Poprawia też same pliki:** przycina, stabilizuje i spowalnia klipy, usuwa logotypy i kurz z matrycy, prostuje horyzont

| Porównywanie podobnych ujęć | Szukanie marek |
| --- | --- |
| ![Dwa podobne ujęcia obok siebie](docs/compare.png) | ![Marka znaleziona w klipie](docs/brands.png) |
| **Usuwanie napisów i logotypów** | **Usuwanie kurzu z matrycy** |
| ![Zaznaczanie napisu na zdjęciu](docs/retouch.png) | ![Plamki kurzu znalezione na niebie](docs/dust.png) |

Wszystko jest opisane w [poradniku](docs/guide.pl.md).

## Jak to działa

1. **Wybierz folder** i kliknij **Opisz**. Jeśli chcesz, aby w opisach było miejsce, podaj je we wskazówkach dla AI.
2. **Przejrzyj opisy** i popraw, co chcesz.
3. **Kliknij Zapisz** i wgraj kopie do swoich agencji. Pliki CSV są w tym samym folderze.

AI pisze po angielsku, bo tego oczekuje większość agencji. Jeśli potrzebujesz opisów po polsku, poproś o to we wskazówkach.

## Agencje

Sprawdzone na prawdziwych plikach: **Adobe Stock** i **Shutterstock**.

Obsługiwane są też Pond5, Magnific (Freepik), iStock, Depositphotos, 123RF, Vecteezy, Dreamstime i Alamy. Tu nie było
jeszcze prób z prawdziwym wgrywaniem, więc zacznij od jednego pliku. W [poradniku](docs/guide.pl.md#agencje) jest tabela
z informacją, co działa z którą agencją.

## Pobieranie

**[Pobierz Kadrigo na Windowsa](../../releases/latest/download/Kadrigo-setup.exe)** i otwórz pobrany plik. Działa na
Windowsie 10 i 11. Link zawsze prowadzi do najnowszej wersji, która przeszła wszystkie testy. Starsze wersje, od 0.24.0, znajdziesz
w [Releases](../../releases), a listę zmian w [changelogu](CHANGELOG.md) (po angielsku).

To wersja alfa: nowe wydania pojawiają się często i nie wszystko jest jeszcze ustalone. Przejrzyj opisy, zanim wyślesz pliki.

## Pytania

<details>
<summary><b>Dlaczego Windows ostrzega przed instalatorem?</b></summary>

Aplikacja nie ma jeszcze podpisu cyfrowego, a Windows ostrzega przed każdym takim programem. Kliknij **Więcej informacji**, a potem **Uruchom mimo
to**. Kod jest otwarty, a przy każdym [wydaniu](../../releases/latest) jest suma SHA-256 instalatora, więc możesz
sprawdzić, czy masz ten sam plik.
</details>

<details>
<summary><b>Ile kosztuje AI?</b></summary>

Aplikacja jest darmowa. Za AI płacisz bezpośrednio jej dostawcy, przez własny klucz API. Z Claude opisanie 1000 zdjęć
kosztuje około 0,30 USD w jakości Szybkiej i około 6 USD w Dokładnej. W aplikacji możesz ustawić miesięczny limit.
[Model na własnym komputerze](docs/guide.pl.md#wybór-ai) jest darmowy, ale wymaga dobrej karty graficznej i większej liczby
poprawek.
</details>

<details>
<summary><b>Czy da się używać bez AI?</b></summary>

Tak. Kliknij **Opisz ręcznie**. Szablony, pliki CSV, przycinanie, retusz i sprawdzanie wymagań agencji działają bez AI.
</details>

<details>
<summary><b>Co wychodzi z mojego komputera?</b></summary>

Nic, jeśli nie używasz AI albo masz model na swoim komputerze. W innym przypadku dostawca AI dostaje pomniejszone zdjęcie
lub sześć kadrów z klipu, bez GPS i danych aparatu. Aplikacja nie zbiera o Tobie żadnych danych. Więcej jest
w [poradniku](docs/guide.pl.md#co-wychodzi-z-komputera).
</details>

<details>
<summary><b>Czy może uszkodzić moje pliki?</b></summary>

Kadrigo nigdy nie zapisuje niczego w oryginałach. Opisy trafiają do kopii w osobnym folderze.
</details>

<details>
<summary><b>Czy działa na Macu albo z plikami RAW?</b></summary>

Jeszcze nie. Nie ma też na razie wysyłania plików prosto do agencji.
</details>

## Pomoc i opinie

Pytania zadawaj w [Discussions](../../discussions), także po polsku. Jeśli coś nie działa albo masz pomysł,
[napisz zgłoszenie](../../issues/new/choose). Przycisk **Opinie** w aplikacji przygotuje potrzebne szczegóły, bez nazw
Twoich plików.

## Wsparcie

Kadrigo jest darmowe, ze wszystkimi funkcjami. Jeśli oszczędza Ci czas, możesz wesprzeć jego rozwój przez
[buycoffee.to](https://buycoffee.to/ircys), [GitHub Sponsors](https://github.com/sponsors/Ircys) lub
[Ko-fi](https://ko-fi.com/ircys). Gwiazdka na GitHubie też pomaga, bo dzięki niej więcej osób trafi na Kadrigo.

## Kod źródłowy

Tauri 2, Rust i React. Najważniejsza część jest w [`crates/core/src`](crates/core/src), interfejs w [`src`](src), a okno
w [`src-tauri/src`](src-tauri/src). Jak zbudować aplikację i dodać coś od siebie, opisuje [CONTRIBUTING.md](CONTRIBUTING.md).
Problemy z bezpieczeństwem zgłaszaj [w ten sposób](SECURITY.md).

## Licencja

[GPL-3.0](LICENSE). Kadrigo projektuje i testuje [Ircys](https://github.com/Ircys), a kod powstaje z pomocą AI. Aplikacja
zawiera [FFmpeg i ExifTool](installer/THIRD-PARTY-LICENSES.txt), a licencje wszystkich bibliotek są po instalacji w pliku
`THIRD-PARTY-LICENSES.txt`.

Zdjęcia na zrzutach ekranu są w domenie publicznej i pochodzą ze [scikit-image](https://scikit-image.org). Klipy,
światłomierz i flaga są z [Pexels](https://www.pexels.com). Kurz na fladze został domalowany na potrzeby zrzutu. Projekt nie
jest powiązany z Anthropic, Google, OpenAI, Ollamą ani z żadną z agencji.
