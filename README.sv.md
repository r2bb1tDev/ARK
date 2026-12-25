<p align="center"><b>ARK</b><br>Autonomt kunskapsarkiv</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Svenska</b></p>

# ARK — autonomt kunskapsarkiv

**Bevara teknisk kunskap oberoende av molnet.**

ARK är en plattform som i första hand fungerar offline för att bevara, undersöka, återställa och dela teknisk dokumentation, ursprungliga 3D-modeller och tillhörande underlag. Den är avsedd för civil teknisk utbildning, verkstäder, forskning, expeditioner och framtida självförsörjande bosättningar.

Ett tekniskt dokument räcker sällan på egen hand. ARK för samman källan, versionen, 3D-modellen, arbetsbeskrivningar, granskningshistorik och observationer i en portabel kunskapskapsel. Mottagaren kan använda materialet lokalt utan ständig internetanslutning eller en obligatorisk central server.

**Status:** privat teknisk förhandsversion 0.5.1 för Windows x64. Den inbyggda verifieringen klarades; den föregående nya Windows-användarprofilen klarade installation, uppgradering, start och standardavinstallation med bevarad syntetisk SQLite-databas och testfil. Det kompakta installationspaketet på 4,86 MB byggdes från exakt CI-binär och ARK:s uppdateringssignatur verifierades oberoende mot ägarens publika nyckel. Det är inte Authenticode-signerat; ingen offentlig GitHub-version eller verklig signerad uppdatering har publicerats eller genomförts. Tester på oberoende fysiska enheter, ren Windows utan nät och fysisk optik återstår. Detta är inte ett certifierat industrisystem.

## Arkitektur och funktioner

| Modul | Funktion |
|---|---|
| Workstation | Lokalt SQLite/FTS-arkiv, originaldokument, sökbara kunskapsposter, utrustningspass, granskningskö, lager och journal. |
| Vault | Förlustfri Zstandard-komprimering, innehållsbaserad deduplicering, SHA-256-integritetskontroll, säkerhetskopiering och exakt byteåterställning. Komprimeringsgraden beror på datamaterialet. |
| Capsules / Noosphere | Portabla paket med exakta original, källhistorik, oberoende läsare, Ed25519-signaturer, uttryckligt betrodda fingeravtryck och manuellt utbyte. TLS 1.3 har testats mellan processer på en dator, inte mellan separata fysiska enheter. |
| Teknisk atlas | Interaktiva statiska GLB-modeller, enskilda komponenter, rotation, zoom, sprängvyer och länkar till källan. |
| Pocket | Fristående HTML-visare som fungerar offline och ett lokalt kapselbibliotek; observationer och mätningar kan exporteras för granskning. Inget molnkonto krävs. Mobilapp och godkännandetester mellan enheter återstår. |
| Core | Lokal katalogpilot, kommandoradsverktyg, HTTP via loopback, rollbaserad åtkomst och signerade index. Inte en produktionslösning för företag. |
| HoloStation | Modulär visningsstation med synkroniserad modellvisning, kalibrering, interaktiv monteringsguide och exporterbar geometri för utbildningsstöd i STL/3MF. |
| CAL-001 | Egen utbildningsmodell med tre delar, digitalt kontrollerade mått och källdata. Fysisk tillverkning och mätning återstår att verifiera. |

## Så använder du ARK

1. Öppna en självständig utbildningskapsel utan att importera den till ditt personliga arkiv.
2. Granska källan, versionen, originalmodellen och integritetskvittot. Verifiera signaturen mot ett separat känt fingeravtryck.
3. Återställ de exakta originalbyten med Workstation eller den oberoende Node-läsaren.
4. Öppna samma kapsel i Pocket, undersök geometrin, dokumentera verkliga observationer och exportera en anteckning för granskning.
5. Exportera vid behov de separata STL-filerna för utbildningsmodellen CAL-001. Delarna är okritiska demonstrationsobjekt, inte certifierade tillverkningsritningar.
6. Dela en vald kapsel manuellt med en annan behörig nod. Förvara oberoende säkerhetskopior.

## HoloStation: från skärm till rumslig visualisering

ARK skiljer på tre tekniker. Den enkla P0-prototypen använder reflektion i en genomskinlig skiva. AIRR P1-experimentet syftar till en verklig **plan bild i luften** med hjälp av optik. Ingen av dessa tekniker utgör ett fritt svävande volymetriskt hologram. Äkta rumslig visualisering från flera betraktningsvinklar är ett långsiktigt forskningsmål, inte en bevisad funktion i dagens programvara.

Stationens mål är att användaren ska kunna anpassa storleken, undersöka monteringen, skriva ut lämpliga stöd, kalibrera bilden och styra ARK:s visuella moduler. Programvara, modeller och simuleringar finns; fysisk optik, geststyrning och optisk prestanda behöver fortfarande undersökas. Förhandsversionen kräver inga laserbaserade eller farliga optiska experiment.

## Bygg och verifiera

Windows x64: Rust, MSVC-byggverktyg, Node.js 24 (med inbyggt Zstd), Microsoft WebView2 Runtime och PowerShell. Använd de versioner som anges i byggflödet.

```powershell
pwsh -File tools/ci-check.ps1
```

Lägg till `-Offline` om en fullständig lokal Cargo-cache finns. Version 0.4.35 har klarat lokala nativa tester och oberoende formatkontroller, inklusive 57 Rust-tester, 327 kontroller av det nativa gränssnittet, exakt CAL-001-export, kompatibilitet med syntetiska Pocket-observationer, återställning och lokalt TLS-utbyte. Detta är inte en extern säkerhetsrevision, fysisk optisk provning eller certifiering.

Den kompakta förhandsversionen kräver inga externa AI-tjänster eller något GitHub-konto. Installation av beroenden kan kräva internet. Windows x64 är den lokalt verifierade plattformen; andra plattformar har inte verifierats.

## Dokumentation

- [Guide för första starten (ryska)](ARK_FIRST_RUN_RU.md)
- [ARK:s kapselformat](docs/ARK_CAPSULE_FORMAT_V1.md)
- [Format för Pocket-observationer](docs/ARK_POCKET_NOTE_FORMAT_V1.md)
- [Pocket-guide (ryska)](ARK-Pocket-P1/README_RU.md)
- [Core-guide (ryska)](ARK-Core-P0/README_RU.md)

## Utvecklingsplan

- **0.5.0:** första tydligt avgränsade tekniska förhandsversionen, versionsdokumentation, licensinformation för källkod och binärer, återställning och oberoende enhetstester när sådana är möjliga.
- **Nästa steg:** bättre portabelt kunskapsutbyte, reproducerbar driftsättning, verifierbara observationsflöden och praktisk stationsmontering.
- **Forskning:** prisvärda luftbilder, bättre betraktningsgeometri, tillgänglighet, valfri handsfree-styrning och på sikt en rumslig display för flera betraktare. Resultat mäts och publiceras först när de är verifierade.
- **Långsiktigt:** självständiga lokala kunskapsnät för utbildning, forskning och isolerad civil infrastruktur, inklusive avlägsna och framtida bosättningar i rymden.

## Säkerhet, integritet och begränsningar

Lokala data stannar lokalt tills användaren uttryckligen väljer att dela dem. En kontrollsumma, signatur eller källhänvisning kan visa integritet och ursprung, men inte att ett påstående är sant eller en komponent säker. Spara oberoende säkerhetskopior. Använd inte förhandsversionen som enda kopia av oersättlig information, för säkerhetskritisk tillverkning, vapen eller obevakad styrning.

GitHub är avsett för källkod, versioner och CI, inte som obligatorisk permanent lagring eller server för ARK-noder.

## Licens

ARK:s egen programvara: [Apache-2.0](LICENSE), med [licensens omfattning](LICENSE_SCOPE.md) och [NOTICE](NOTICE). Tredjepartsprogramvara, inklusive inbäddade fzstd, behåller sina ursprungliga villkor. Användardata licensieras inte av ARK. Slutlig licensinformation och materialens ursprung granskas inför den offentliga versionen.

ARK är ett oberoende projekt. Dess egen programvara och visuella identitet skiljer sig från de fiktiva världar som inspirerade konceptet.

- [Information om versionskandidaten](docs/RELEASE_NOTES.md)
- [Materialets ursprung](docs/ASSET_PROVENANCE.md)
- [Licensinformation](third-party/README.md)
