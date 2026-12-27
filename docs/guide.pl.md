# Poradnik Kadrigo

[Strona główna](../README.pl.md) · [In English](guide.md)

- [Opisywanie folderu](#opisywanie-folderu)
- [Jakie pliki otwiera i zapisuje](#jakie-pliki-otwiera-i-zapisuje)
- [Agencje](#agencje)
- [Marki na zdjęciach](#marki-na-zdjęciach)
- [Przycinanie, stabilizacja i zwolnione tempo](#przycinanie-stabilizacja-i-zwolnione-tempo)
- [Retusz](#retusz)
- [Wybór AI](#wybór-ai)
- [Co wychodzi z komputera](#co-wychodzi-z-komputera)

Większość zrzutów pokazuje aplikację po angielsku. Język zmienisz w **Ustawieniach**.

## Opisywanie folderu

Wybierz folder ze zdjęciami lub klipami i kliknij **Opisz** albo **Opisz ręcznie**. Gdy opisy są w porządku, kliknij
**Zapisz**. Kopie i pliki CSV dla agencji trafią do nowego folderu obok oryginalnego. Oryginały się nie zmieniają. Jeśli
plik ma już opis, na przykład z Lightrooma, zaczynasz od niego.

![Sześć opisanych plików](describe.pl.png)

AI nie zgaduje miejsc, więc napisz, gdzie powstały ujęcia: raz dla całego folderu albo osobno dla pliku. Wskazówki możesz
pisać w dowolnym języku. Opisy powstają po angielsku, chyba że poprosisz tam o inny język.

Kadrigo podpowiada też, które pliki nie spełniają wymagań technicznych Twoich agencji, na przykład gdy zdjęcie ma mniej
niż 4 MP albo klip trwa ponad 60 sekund. Wskazuje pliki, które wyglądają na nieostre, i ujęcia prawie takie same, bo
agencje często je odrzucają. Pod prawym przyciskiem myszy są narzędzia, takie jak przycinanie i retusz, oraz **Pomiń**.

Zaznacz kilka plików, aby pracować tylko na nich: zmienić razem słowa kluczowe, licencję lub miejsce, skopiować opis
z jednego do pozostałych albo zapisać tylko te. **Szablony** jednym kliknięciem dodają słowa kluczowe, wskazówki i miejsca,
których często używasz.

![Kilka zaznaczonych plików](selected.png)

Gdy ujęcia są prawie takie same, **Porównaj** pokazuje je obok siebie i powiększa na wszystkich to samo miejsce.

![Porównywanie podobnych ujęć](compare.png)

Słowa kluczowe to kafelki, które możesz przeciągać. Kolejność ma znaczenie, bo dla agencji najważniejsze są pierwsze.

Pliki redakcyjne? Wpisz raz miasto, kraj i datę, a pojawią się na początku każdego opisu, na przykład
`KRAKOW, POLAND – DECEMBER 23, 2026:`.

![Licencja, miejsce i wskazówki dla całego folderu](folder.png)

Foldery zostają na pasku z boku, dopóki ich nie usuniesz. Opisy i wskazówki zapisują się w trakcie pracy, więc nie znikną
po zamknięciu aplikacji ani po awarii prądu, nawet przed zapisaniem kopii. Podglądy też zostają na dysku, dlatego
następnym razem folder otworzy się od razu.

Nowe pliki dodane do otwartego folderu same pojawiają się na liście po kilku sekundach. Na długiej liście pomaga
**Szukaj** (Ctrl+F): przeszukuje nazwy, tytuły, opisy i słowa kluczowe.

Wszystkie opisy są też w **Historii**. Możesz je tam przeszukiwać i kopiować ręcznie, jeśli formularz agencji nie odczyta
metadanych.

![Historia opisanych plików](history.png)

## Jakie pliki otwiera i zapisuje

- Zdjęcia: JPG, PNG, HEIC, TIFF, WebP, AVIF, BMP
- Klipy: MP4, MOV, M4V, MKV, AVI, WebM, MTS, M2TS, MPG, WMV, 3GP

Kopie powstają w formatach, które przyjmują agencje. Zdjęcia są zapisywane jako JPG w sRGB. PNG zostaje tylko wtedy, gdy
ma przezroczyste tło, bo takie przyjmują Adobe Stock i Vecteezy. Klipy inne niż MOV stają się MP4, H.265 zmienia się
w H.264, HDR dostaje zwykłą jasność, a klip w 29,9 lub 24,95 kl./s równą liczbę klatek. W **Ustawieniach** możesz to
wyłączyć dla plików, które agencje i tak przyjmą.

![Ustawienia](settings.png)

Jeśli wysyłasz oryginały i potrzebujesz tylko opisów, wybierz **Zapisz tylko CSV** z menu **…** na dole. Pliki CSV trafią
obok oryginałów, a kopie nie powstaną.

**Usuń metadane** działa odwrotnie: zapisuje kopię bez opisów, danych aparatu, daty i miejsca, dla jednego pliku albo
całego folderu. Takie kopie trafiają do folderu z dopiskiem „- clean”. Obraz nie jest ponownie kompresowany. Profil
kolorów i obrót zostają, bo bez nich zdjęcie wyglądałoby inaczej. Dodatkowa warstwa HDR z JPG-ów z niektórych telefonów
znika razem z resztą.

Klipy można zapisać bez dźwięku. Shutterstock odrzuca klipy komercyjne ze zbędnym dźwiękiem, a nagrane głosy wymagają
pisemnej zgody (model release).

## Agencje

Kliknij **Agencje** i zaznacz te, w których sprzedajesz. W tym samym oknie zobaczysz ich wymagania.

![Wybór agencji](agencies.png)

| Agencja | Sprawdzane pliki | CSV |
| --- | --- | --- |
| Adobe Stock | zdjęcia, klipy | sprawdzony na prawdziwych plikach |
| Shutterstock | zdjęcia, klipy | sprawdzony na prawdziwych plikach |
| Pond5 | zdjęcia, klipy | oficjalny format |
| Magnific (Freepik) | zdjęcia, klipy | oficjalny format |
| iStock (Getty Images) | nie, wymagania widać dopiero po zalogowaniu | niepotwierdzony |
| Depositphotos | zdjęcia, klipy | niepotwierdzony |
| 123RF | zdjęcia, klipy | niepotwierdzony |
| Vecteezy | zdjęcia, klipy | niepotwierdzony |
| Dreamstime | zdjęcia | brak, opisy są w plikach |
| Alamy | zdjęcia | brak, opisy są w plikach |

„Niepotwierdzony” znaczy, że agencja nie opisuje publicznie swojego formatu, a ten powstał na podstawie porad innych
autorów. Najpierw wypróbuj go na jednym pliku. Jeśli nie zadziała, [daj znać](../../../issues/new/choose).

Adobe Stock odczytał tytuł i słowa kluczowe ze zdjęcia i z klipu, a kategorię z CSV. Shutterstock odczytał je tylko ze
zdjęcia. Do klipów potrzebny jest CSV, tak samo jak do kategorii wszystkich plików. Jeśli po jego wgraniu nic się nie
zmieni, odśwież stronę.

## Marki na zdjęciach

Agencje odrzucają pliki komercyjne z widocznymi znakami towarowymi, a przy rozpoznawalnych osobach wymagają podpisanej
zgody (model release). AI zwraca uwagę na jedno i drugie już podczas opisywania. Dokładniej sprawdza **Sprawdź marki**: do
20 dużych kadrów z klipu albo zdjęcie w czterech częściach. Cenę zobaczysz, zanim zacznie.

![Marka znaleziona w klipie i fragment, w którym jej nie ma](brands.png)

To pomoc, a nie gwarancja. Coś małego nadal może się prześlizgnąć.

## Przycinanie, stabilizacja i zwolnione tempo

Jeśli marki nie widać tylko w części klipu, Kadrigo wskaże ten fragment, a **Przytnij** otworzy się z gotowym zaznaczeniem.
Możesz zacząć i skończyć na dowolnej klatce. Fragment jest wtedy ponownie kompresowany w wysokiej jakości. Możesz też
zostawić oryginalną kompresję, a początek przesunie się do najbliższej klatki kluczowej.

Ujęcie z ręki? **Stabilizuj obraz** w tym samym oknie wygładza ruch na Twoim komputerze, bez AI. Lekko powiększa obraz, aby
ukryć ruchome brzegi. Krzywy horyzont naprawi **Wyprostuj**: narysuj wzdłuż niego linię, a klip zostanie obrócony do poziomu.

Klipy nagrane w co najmniej 48 kl./s możesz spowolnić w polu **Tempo**. Każda klatka jest wyświetlana dłużej i żadna nie
jest dorabiana, więc obraz pozostaje tak samo ostry. Klip w 50 kl./s staje się zwolnionym tempem w 25 kl./s, bez dźwięku.

Możesz też zapisać pojedynczy kadr jako zdjęcie. Kadr z klipu 4K ma 8 MP, a agencje wymagają co najmniej 4.

![Przycinanie klipu](trim.png)

## Retusz

**Retuszuj** usuwa to, co zaznaczysz, i wypełnia miejsce otoczeniem. Potrafi też rozmywać, a zdjęcia kadrować i prostować.
Wszystko działa na Twoim komputerze, bez AI, więc nic nie kosztuje.

![Usuwanie napisu ze zdjęcia](retouch.png)

![Kadrowanie zdjęcia](crop.png)

**Kurz** znajduje na niebie ciemne plamki po kurzu na matrycy i usuwa wszystkie naraz. W klipie plamki stoją w miejscu,
a wszystko za nimi się porusza. Kadrigo mierzy, ile światła zabiera każda z nich, i je przywraca, dzięki czemu szczegóły
pod plamką zostają.

![Plamki kurzu znalezione na niebie](dust.png)

Retusz dobrze radzi sobie z napisami i logotypami na gładkim tle lub równym wzorze. Nie wie jednak, na co patrzy, więc
duże obiekty i twarze wychodzą źle:

![Co usuwanie potrafi, a czego nie](retouch-example.jpg)

W klipie narysuj prostokąt na jednej klatce, a Kadrigo będzie śledzić zaznaczone miejsce na pozostałych, także gdy kamera
się porusza, obraca lub zbliża:

![Baner usunięty z ujęcia z drona](retouch-clip.jpg)

Najlepiej działa to na płaskich rzeczach, takich jak szyldy, ściany i urządzenia. Logo na pofałdowanym materiale lepiej
rozmyć. Jeśli coś zniknie na chwilę i wróci, zaznacz to ponownie. Nowy klip jest jeszcze raz kompresowany w wysokiej jakości.

## Wybór AI

Kliknij **Skonfiguruj AI**, a później zmienisz wybór w **Ustawieniach**. Wszystkie klucze zostają zapisane, więc możesz się
między nimi przełączać.

![Wybór AI](ai.png)

| AI | Czego potrzebujesz | 1000 zdjęć, Szybka | 1000 zdjęć, Dokładna | Sprawdzone |
| --- | --- | --- | --- | --- |
| Claude | [klucz API](https://platform.claude.com/settings/keys) i doładowane konto | ok. 0,30 USD | ok. 6 USD | na prawdziwych zdjęciach i klipach |
| Gemini | [klucz API](https://aistudio.google.com/apikey) i włączone płatności | ok. 3 USD | ok. 10 USD | nie na prawdziwym koncie |
| OpenAI | [klucz API](https://platform.openai.com/api-keys) i doładowane konto | ok. 0,80 USD | ok. 8 USD | nie na prawdziwym koncie |
| Model lokalny | [Ollama](https://ollama.com/download) i dobra karta graficzna | za darmo | | na trzech plikach, z gemma3:4b |

Ceny są z grudnia 2026. Dla Claude zostały zmierzone, a dla Gemini i OpenAI pochodzą z cenników. Instrukcje dla AI powstały
i były testowane z Claude, więc inne modele mogą trzymać się ich mniej dokładnie. Jeśli używasz Gemini lub OpenAI,
[napisz, jak poszło](../../../issues/new/choose).

Aby użyć modelu lokalnego, zainstaluj Ollamę, wpisz w Terminalu `ollama pull gemma3:4b` i wybierz model w aplikacji. Opisy
będą prostsze i będą wymagać więcej poprawek: 10–15 słów kluczowych, a czasem brak kategorii. **Sprawdź marki** działa
tylko z płatnym AI.

## Co wychodzi z komputera

Nic, jeśli opisujesz ręcznie albo używasz modelu lokalnego. W innym przypadku wybrany dostawca AI dostaje zdjęcie
pomniejszone do 1024 px albo sześć kadrów z klipu, bez GPS i danych aparatu. **Sprawdź marki** wysyła więcej większych
obrazów, ale tylko z pliku, dla którego klikniesz ten przycisk. Klucze API są przechowywane w Menedżerze poświadczeń Windows.

Za AI płacisz bezpośrednio jej dostawcy. Z Claude jakość Dokładna daje wyraźnie lepsze opisy niż Szybka, a **Sprawdź marki**
kosztuje do około 0,12 USD za klip w Dokładnej i poniżej 0,01 USD w Szybkiej. Kadrigo sumuje miesięczne wydatki
i zatrzyma się przed limitem, który ustawisz.
