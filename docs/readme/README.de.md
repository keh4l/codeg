<h1 align="center">
  <img src="../../public/icon.svg" alt="Codeg logo" width="56" align="absmiddle" /> Codeg – angepasste Version
</h1>

<p align="center">
  <a href="https://github.com/keh4l/codeg/releases/latest"><img src="https://img.shields.io/github/v/release/keh4l/codeg?style=flat&color=e91e63" alt="Neuestes Release" /></a>
  <a href="https://github.com/spacering-net/codeg"><img src="https://img.shields.io/badge/upstream-spacering--net%2Fcodeg-24292f?style=flat" alt="Upstream" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/github/license/keh4l/codeg?style=flat" alt="Lizenz" /></a>
</p>

<p align="center">
  <sub><a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.es.md">Español</a> · <strong>Deutsch</strong> · <a href="./README.fr.md">Français</a> · <a href="./README.pt.md">Português</a> · <a href="./README.ar.md">العربية</a></sub>
</p>

<p align="center">
  <strong><a href="https://github.com/spacering-net/codeg">Codeg</a>, der Multi-Agent-Coding-Workspace von xintaofei, angepasst von keh4l</strong><br/>
  Alle KI-Coding-Agenten an einem Ort, die zusammenarbeiten. Dieses Projekt basiert auf Codeg und wird eigenständig gepflegt.
</p>

<h3 align="center"><a href="https://github.com/keh4l/codeg/releases/latest"><ins>Download</ins></a> · <a href="#installation"><ins>Installation</ins></a> · <a href="https://docs.codeg.app"><ins>Offizielle Doku</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/workspace-dark.png" />
    <img src="../images/workspace-light.png" alt="Der Codeg-Workspace: eine Unterhaltung mit einem Agenten neben seinen Live-Diffs und den Projektdateien" width="960" />
  </picture>
</p>

## Unterschiede zur offiziellen Version

<table>
  <tr>
    <td width="50%" valign="top">🪟 <strong>Tabs pro Fenster</strong><br/>Mit mehreren Fenstern auf einem Server lässt sich die Tab-Synchronisierung abschalten, dann behält jedes Fenster seine eigenen Tabs; Unterhaltungen und Nachrichten werden weiter synchronisiert.</td>
    <td width="50%" valign="top">🌐 <strong>Übersetzte Antworten und Nachrichten</strong><br/>Jeder Abschnitt einer Agentenantwort wird in deine Sprache übersetzt, sobald er fertig ist, auch Denkprozesse, Fragekarten und Aufgabenlisten, und eine Nachricht wird per Tastendruck ins Englische übersetzt, mit Übersetzungsmodellen von Alibaba Cloud oder Tencent Cloud in etwa einer Sekunde pro 1.000 Zeichen.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🧩 <strong>Sitzungen von Claude-Code-Subagenten</strong><br/>Subagent-Zeilen bekommen „Konversation anzeigen“, das wie bei Codex die vollständige Unterhaltung öffnet; einem Subagenten lässt sich bei der Arbeit zusehen.</td>
    <td width="50%" valign="top">📑 <strong>Tab-Menü direkt auf dem Tablet öffnen</strong><br/>Auf Tablets mit breitem Bildschirm fehlt der Rechtsklick: Neben „Neue Konversation“ erscheint in jeder Tableiste ein „⋯“-Button für Kacheln, Teilen, Verschieben und Schließen mit einem Tipp; ein langes Drücken ohne Ziehen öffnet das Menü ebenfalls, während Ziehen wie gewohnt sortiert.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🎨 <strong>Agenten erzeugen Bilder</strong><br/>Adresse, Schlüssel und Modelle von OpenAI, Grok, Gemini oder einem Relay eintragen, und jeder Agent mit MCP-Unterstützung kann Bilder erzeugen und bearbeiten und dort speichern, wo er es angibt; das Bild erscheint in der Konversation, und der Schlüssel geht nie durch den Agenten.</td>
    <td width="50%" valign="top">⏳ <strong>Ergebnisse auch bei Agenten mit kurzem Timeout</strong><br/>Manche Agenten warten nur 30 bis 60 Sekunden auf einen Tool-Aufruf. Dieser Build begrenzt jedes Warten je Agent, antwortet rechtzeitig und holt den Rest beim nächsten Aufruf ab, sodass eine langsame Antwort auf eine Frage nicht mehr als keine Antwort zählt.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🗂️ <strong>Nur die Agenten, die du nutzt</strong><br/>Die Einstellungen listen nur die Agenten, die du hinzugefügt hast; der Rest wartet unter „Agenten hinzufügen“, durchsuchbar und mehrere auf einmal hinzuzufügen. Eine neue Installation aktiviert nur, was hier installiert ist, damit die Auswahl für neue Unterhaltungen kurz bleibt.</td>
    <td width="50%" valign="top">📋 <strong>Text auf dem Handy per langem Drücken auswählen</strong><br/>Langes Drücken auf Text in einer Antwort oder im Eingabefeld zeigt die Auswahlgriffe und das Kopiermenü des Handys statt des Konversationsmenüs; wählt man eine Antwort mit dem Finger aus, erscheinen Text kopieren / Zitieren / Fragen unter dem Eingabefeld, abseits des Handymenüs.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🔁 <strong>Server aus dem Web neu starten</strong><br/>Einstellungen → Systemeinstellungen bekommt „codeg neu starten“: codeg auf einem Server startet neu, ohne dass man sich am Server anmelden muss, und die Seite verbindet sich von selbst wieder; eine Sicherung, die auf einem Server wiederhergestellt wird, startet jetzt ebenfalls neu, um wirksam zu werden.</td>
    <td width="50%" valign="top">⏯️ <strong>Subagenten machen nach einem Fehler weiter</strong><br/>Bleibt ein delegierter Subagent stehen, weil das Netz weg war, sein Kontingent aufgebraucht ist, seine Anmeldung abgelaufen ist oder der Anbieter einen Fehler gemeldet hat, kann der Hauptagent ihn in seiner ursprünglichen Sitzung weitermachen lassen – mit Kontext und halb fertiger Arbeit, statt in einer neuen Sitzung von vorn anzufangen.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🧭 <strong>Gruppierte Einstellungen</strong><br/>Die Navigation der Einstellungen steht unter fünf Überschriften; volle Seiten fassen zusammengehörige Optionen auf einer Karte zusammen, jede Seite hat einen Titel, und auf dem Handy drückt ein Auswahlfeld seine Beschreibung nicht mehr zu einem Streifen zusammen.</td>
    <td width="50%" valign="top">↩️ <strong>Subagenten wecken den Hauptagenten, wenn sie fertig sind</strong><br/>Ist ein delegierter Subagent fertig, geht sein Ergebnis von selbst an den Hauptagenten zurück: Ist der frei, startet er einen neuen Durchgang und macht weiter; ist er beschäftigt, bekommt er es im laufenden Durchgang; und schickst du gerade eine Nachricht, geht es mit ihr. Der Hauptagent kann seinen Durchgang beenden, sobald er die Arbeit verteilt hat, statt auf die Ergebnisse zu warten.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🌿 <strong>Subagenten arbeiten in ihrem eigenen Worktree</strong><br/>Der Hauptagent kann einen Subagenten Code in einem eigenen Git-Worktree und Branch ändern lassen, sodass sich mehrere parallel nicht in die Quere kommen; jede Delegation kann ihr eigenes Modell und Reasoning festlegen, und einem fertigen Subagenten lässt sich in derselben Sitzung weitere Arbeit geben.</td>
    <td width="50%" valign="top">🗣️ <strong>Jederzeit einwerfen</strong><br/>Während der Agent antwortet, schickt die Sendetaste deine Nachricht in die laufende Runde, und der Agent liest sie nach dem aktuellen Schritt; mit gedrückter ⌘/Ctrl-Taste wird sie stattdessen für nach der Runde eingereiht. Jeder Agent nimmt Einwürfe an. Die Warteschlange liegt auf dem Server, übersteht also ein Neuladen und folgt dir aufs nächste Gerät; Stopp oder Fehler pausieren sie, bis du fortsetzt.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">✨ <strong>Kompakte Gesprächsansicht im T3-Stil</strong><br/>Klappt die Arbeitsschritte jeder Antwort in eine „Xs gearbeitet“-Zeile ein und zeigt im Lauf nur den aktuellen Schritt; ersetzt Dateikarten durch einen Änderungsbaum und blendet die Antwort-Fußzeile erst bei Hover ein. Mit vier Tool-Sichtbarkeitsstufen, Zeitleisten-Minimap, ⌘/Ctrl+F-Suche über den gesamten Verlauf, rückverlinkten Zitaten, Code-Umbruch &amp; „Im Terminal ausführen“ sowie dem tiefschwarzen „Karbon“-Theme. Jederzeit in den Einstellungen umstellbar.</td>
    <td width="50%" valign="top">🛰️ <strong>Schneller Fernzugriff übers Internet</strong><br/>Die Web-App über eine öffentliche IP: nach dem Neuladen etwa eine Sekunde bis zum Tippen, die letzte Runde einer langen Konversation in unter einer Sekunde sichtbar, und beim Zurückwechseln zu einer gerade gesehenen Konversation kein „Verbinde“ mehr. Ein kurzer Netzaussetzer wird von selbst nachgeholt: kein Hinweis auf Neuverbindung, kein verlorener Text.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">⚡ <strong>Schaltflächen reagieren sofort, Antworten laufen gleichmäßig</strong><br/>Freigeben, Umbenennen, Löschen, Stopp und Einwurf wirken im Moment des Klicks. Eine Anfrage, die nicht ankam, wird wiederholt und nie doppelt ausgeführt; nur ein echter Fehler macht die Änderung rückgängig, mit Hinweis. Bei langsamer Verbindung springt eine Antwort nicht mehr schubweise, sondern erscheint in gleichmäßigem Tempo.</td>
    <td width="50%" valign="top">🏃 <strong>Läuft sichtbar weiter, wenn Claude Code von selbst weitermacht</strong><br/>Ist ein Hintergrundbefehl, Monitor oder Hintergrund-Sub-Agent fertig, macht Claude Code selbst weiter. Dieser Build zeigt diesen Durchgang als laufend mit Stopp-Button an und meldet erst das Ende; auch bei selbst gestarteten Codex- und Grok-Durchgängen wechseln Seitenleiste und Tab auf „In Arbeit“.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🔐 <strong>Mac-Updates ohne wiederholte Schlüsselbundabfragen</strong><br/>Codeg speichert die von ihm verwalteten Tokens, Schlüssel und Anmeldungen verschlüsselt auf diesem Mac. Nach dem einmaligen Import greift ein Update dafür nicht mehr auf den Schlüsselbund zu.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🔀 <strong>Zu einem anderen Agenten verzweigen</strong><br/>Per Rechtsklick lässt sich der Verlauf einer Unterhaltung zu Claude Code, Codex, Google Antigravity, Kiro CLI, Cursor oder Grok verzweigen. Die neue Unterhaltung öffnet sich mit den bisherigen Nachrichten im selben Arbeitsverzeichnis.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🛠️ <strong>Eigenständige Pflege</strong><br/>Entwicklung und Releases laufen eigenständig auf <code>main</code>. Änderungen aus dem Ursprungsprojekt werden nicht mehr regelmäßig übernommen. Zur bisherigen Entwicklung: Das eingebaute Kiro CLI, das diese Version als Erstes hinzugefügt hat, ist seit 0.36.0 Teil der offiziellen Version. Die Zusammenfassungen von Claudes Denken nutzen seit 0.41.3-1 den Schalter der offiziellen Version: „Zusammenfassungen von Claudes Denken anzeigen“ unter Einstellungen → Agenten → Claude Code, standardmäßig aus. Seit 0.46.0-1 wird die vorgeschlagene nächste Nachricht wie in der offiziellen Version übernommen, inzwischen mit der Leertaste oder Tab. Seit 0.49.0 läuft das Anlegen und Ändern von Assistenten über die persönlichen Assistenten der offiziellen Version (per natürlicher Sprache mit Bestätigungskarte und Rückgängig). Der mobile Tab-Umschalter und das automatische Anheften geöffneter Tabs auf dem Handy sind seit 0.50.2 Teil der offiziellen Version (der Zähler-Button in der Titelleiste wechselt Gespräche und Dateien). Das Live-Streaming selbst gestarteter Codex-Durchgänge kam 0.51.0 in die offizielle Version; dieser Build behält Claude-Code-Eigendurchgänge und den „In Arbeit“-Status in der Seitenleiste.</td>
  </tr>
</table>

<details>
<summary><strong>Tabs pro Fenster</strong> – Details</summary>
<br/>

- Gesteuert über „Konversationstabs fensterübergreifend synchronisieren“ unter Einstellungen → Allgemein, standardmäßig an: Alle Fenster und Geräte am Server (Computer, Tablet, Handy) teilen sich wie im offiziellen Build einen Satz geöffneter Tabs.
- Ausgeschaltet lässt das Öffnen, Fokussieren oder Schließen eines Konversationstabs in einem Fenster die anderen unverändert, und nach dem Neuladen kommen die Tabs genau dieses Fensters zurück.
- Unterhaltungen, Nachrichten und Löschungen erreichen unabhängig von der Einstellung immer alle Fenster.
- Die Einstellung liegt auf dem Server: Wer sie in einem beliebigen Fenster oder auf einem beliebigen Gerät umschaltet, schaltet alle mit diesem Server verbundenen Fenster und Geräte mit um. (Bis 0.35.2-1 wurde sie pro Browser gespeichert und war im Browser standardmäßig aus.)
- Upstream angefragt in [spacering-net/codeg#547](https://github.com/spacering-net/codeg/issues/547).

</details>

<details>
<summary><strong>Übersetzte Antworten und Nachrichten</strong>: Details</summary>
<br/>

- Wird unter Einstellungen → Übersetzung mit einem API-Schlüssel von [Alibaba Cloud Bailian](https://bailian.console.aliyun.com/) oder [Tencent Cloud TokenHub](https://console.cloud.tencent.com/tokenhub/apikey) aktiviert; abgerechnet wird nach den Regeln der jeweiligen Plattform. Standard ist `qwen-mt-flash` von Bailian, das im Test etwa 0,5 s pro Absatz brauchte.
- Antworten: Ist der Schalter „Antworten übersetzen“ an, wird jeder Abschnitt einer Antwort übersetzt, sobald der Agent ihn fertig hat (zu einem Tool-Aufruf oder Denkprozess übergeht oder die Runde endet) – als Ganzes in einer Anfrage, damit das Modell ihn vollständig sieht – und anstelle des Originals angezeigt; solange der Agent schreibt, siehst du das Original. Die Übersetzen-Schaltfläche unter jeder Antwort wechselt zurück zum Original oder übersetzt bei ausgeschalteter Automatik nur diese Antwort. Denkprozesse werden beim Aufklappen übersetzt (die einzeilige Überschrift, die auch zugeklappt zu sehen ist, bleibt im Original) und folgen derselben Schaltfläche; Codeblöcke und Tool-Aufrufe werden nicht übersetzt. Die Kopieren-Schaltfläche kopiert, was gerade angezeigt wird.
- Sitzungsnamen: Bei aktiver automatischer Antwortübersetzung erscheinen auch die Namen, die der Agent Sitzungen gibt, in deiner Sprache – in der Seitenleiste, den Tabs und der Gesprächskopfzeile. Einen selbst vergebenen Namen lässt sie, wie er ist; fährst du in der Seitenleiste über eine Sitzung, siehst du das Original.
- Fragekarten: Stellt dir ein Agent eine Frage, erscheinen Frage und Optionen standardmäßig übersetzt (abschaltbar unter Einstellungen → Übersetzung), und die Schaltfläche oben rechts auf der Karte wechselt zwischen Original und Übersetzung; die Antwort nennt weiterhin die Option des Agenten. Eine unter „Andere“ getippte Antwort wird mit der Schaltfläche daneben oder `⌘⇧L` in die Zielsprache übersetzt, und dieselbe Schaltfläche stellt sie wieder her; mit „Beim Senden übersetzen“ geschieht das beim Absenden. Als geheim markierte Fragen werden nie zur Übersetzung geschickt.
- Aufgabenlisten: Die Schritte der Aufgabenliste eines Agenten (die Zeile „Plan aktualisiert“ in einer Antwort, der schwebende Plan über der Unterhaltung und der Plan in den Sitzungsdetails) erscheinen standardmäßig übersetzt, die ganze Liste in einer Anfrage (abschaltbar mit „Aufgabenlisten automatisch übersetzen“ unter Einstellungen → Übersetzung). Die Schaltfläche unter der Liste, wenn diese Zeile aufgeklappt ist (beim schwebenden Plan in seiner Titelleiste), wechselt zwischen Original und Übersetzung; ist der Schalter aus, übersetzt dieselbe Schaltfläche von Hand.
- Nachrichten: Die Übersetzen-Schaltfläche des Eingabefelds, `⌘⇧L` (`Strg+Umschalt+L` unter Windows und Linux) oder das Kontextmenü übersetzen das Eingabefeld direkt in die Zielsprache (standardmäßig Englisch). Erwähnungen, Slash-Befehle, Pfade und Code bleiben unverändert, und `⌘Z` holt das Original in einem Schritt zurück. Übersetzt wird erst, wenn du es auslöst – ein halb geschriebener Entwurf verlässt den Rechner nie. „Beim Senden übersetzen“ erledigt das bei jedem Senden. Nach dem Senden wechselt die Übersetzen-Schaltfläche neben der Nachricht zurück zu dem, was du vor dem Übersetzen geschrieben hast, und Kopieren folgt der Anzeige.
- Bei einem Anfragelimit wird auf `qwen-mt-lite` oder die andere Engine ausgewichen; ein Glossar legt fest, wie bestimmte Begriffe übersetzt werden, und ein Eintrag ohne Übersetzung lässt seinen Begriff unverändert.
- API-Schlüssel liegen außerhalb der Hauptdatenbank. Das Augen-Symbol in den Einstellungen zeigt einen gespeicherten Schlüssel an. Übersetzungsanfragen verbinden sich direkt, ohne Proxy, und nehmen den Proxy nur, wenn das Netz keinen anderen Weg nach draußen lässt.
- Übersetzte Antworten dienen nur der Anzeige: Der Verlauf der Unterhaltung behält den Originaltext des Agenten. Was du vor dem Übersetzen einer Nachricht geschrieben hast, wird in der lokalen Datenbank gespeichert; das Leeren des Übersetzungs-Caches löscht es nicht.

</details>

<details>
<summary><strong>Sitzungen von Claude-Code-Subagenten</strong>: Details</summary>
<br/>

- Claude Code speichert die gesamte Unterhaltung jedes Subagenten (Agent- / Task-Tool) in einer eigenen Datei, `~/.claude/projects/<Projekt>/<Sitzungs-ID>/subagents/agent-<id>.jsonl`. Im offiziellen Build zeigt die Zeile des Subagenten nur eine Zusammenfassung des Ablaufs und das Endergebnis (bei einem Subagenten im Hintergrund nicht einmal die Zusammenfassung), und die Datei lässt sich nicht öffnen.
- Dieser Build ergänzt in der Zeile des Subagenten den Link „Konversation anzeigen ↗“, der diese Datei in einem Seitenbereich öffnet: die Aufgabe, die der Subagent bekommen hat, seine Denkprozesse und Antworten und jeden Tool-Aufruf mit Ein- und Ausgabe. Es ist derselbe Link wie in den Subagent-Zeilen von Codex und Grok.
- Der Link erscheint, sobald der Subagent startet, im Vorder- wie im Hintergrund. Wird er geöffnet, während der Subagent noch arbeitet, aktualisiert sich der Bereich alle 2 Sekunden und zeigt den gerade laufenden Tool-Aufruf als laufend an. Nach dem Neuladen der Unterhaltung geöffnet, zeigt er die Datei im damaligen Stand; Schließen und erneutes Öffnen zeigt den aktuellen.
- Auch frühere Unterhaltungen funktionieren, solange die Datei des Subagenten noch da ist.

</details>

<details>
<summary><strong>Tab-Menü direkt auf dem Tablet öffnen</strong> – Details</summary>
<br/>

- Tablets mit breitem Bildschirm (ab 768 px) zeigen die Desktop-Tableiste, in der Kachelansicht, Nach rechts/unten teilen, Teilen und verschieben, In Gruppe verschieben, Andere schließen und Alle schließen im Rechtsklick-Menü liegen. Auf Touchscreens löste langes Drücken bisher immer das Drag-Sortieren aus und blockierte das Menü.
- Auf Geräten mit grobem Zeiger (Tablets) ergänzt dieser Build neben „Neue Konversation“ einen „⋯“-Button in jeder Tableiste (auch in jeder geteilten Gruppe), der das komplette Menü des aktiven Tabs mit einem Tipp öffnet. Am Desktop mit Maus bleibt der Button unsichtbar.
- Um einen inaktiven Tab direkt anzusteuern, 0,5 s gedrückt halten und ohne Bewegung loslassen: Sein Kontextmenü öffnet sich direkt dort; bei mehr als 10 px Bewegung bleibt das Sortieren und gruppenübergreifende Ziehen wie gewohnt aktiv.

</details>

<details>
<summary><strong>Agenten erzeugen Bilder</strong> – Details</summary>
<br/>

- Unter Einstellungen → Bildgenerierung einen Dienst hinzufügen: OpenAI-API (OpenAI selbst, Grok und die meisten Relays) oder Gemini-API (Google selbst oder ein Relay) wählen, die Adresse für die offizielle leer lassen, dann den Schlüssel und Modellnamen wie `gpt-image-2`, `grok-imagine-image-2.0` oder `gemini-3-pro-image` eintragen. Es können mehrere sein. „Testen“ erzeugt ein kleines Bild in niedriger Qualität, um zu prüfen, ob es geht; der Dienst berechnet es.
- Ist der Schalter oben auf der Seite an (derselbe wie „Bilder erzeugen“ unter Einstellungen → Zusammenarbeit → Tools in der Unterhaltung, standardmäßig aus) und hat mindestens ein Dienst Schlüssel und Modell, bekommen Agenten, die danach starten, zwei Tools: `image_generate` und `image_get_result`. Ein Agent kann Modell, Seitenverhältnis, Auflösung und transparenten Hintergrund wählen und Referenzbilder übergeben, um ein vorhandenes Bild zu bearbeiten; ohne Modell gilt das Standardmodell aus den Einstellungen.
- Wo das Bild gespeichert wird, bestimmt der Agent; ein relativer Pfad gilt ab dem Arbeitsordner der Konversation. Ohne Pfad landen Bilder in `~/.codeg/generated-images/<Datum>/`, einem Ordner, den man in den Einstellungen ändern kann.
- Jedes Bild bekommt eine Karte in der Konversation: während der Erzeugung die bisherigen Sekunden, danach das Bild, wo es gespeichert wurde (Klick öffnet es), Dienst und Modell, Größe und Dauer. Das Bild wird aus der Datei gelesen, nach dem Neuladen der Konversation ist es also zu sehen, solange die Datei da ist.
- Standardmäßig bekommt der Agent zusätzlich eine etwa 512 Pixel breite Kopie, damit er das Ergebnis sieht, bevor er entscheidet, ob er es ändert; das belegt etwas von seinem Kontext. In den Einstellungen ausschalten, wenn das Modell des Agenten keine Bilder lesen kann.
- Ein Bild dauert oft zwischen einigen zehn Sekunden und zwei Minuten. Ist das länger, als der Agent auf einen Tool-Aufruf warten kann, bekommt er zuerst eine Job-ID und holt das Bild mit `image_get_result` ab; siehe nächster Abschnitt.
- Den Aufruf macht Codeg selbst; der Agent bekommt nur die Bilddatei. API-Schlüssel liegen außerhalb der Hauptdatenbank und gehören nicht zur Konfigurationssynchronisierung.

</details>

<details>
<summary><strong>Ergebnisse auch bei Agenten mit kurzem Timeout</strong> – Details</summary>
<br/>

- Wie lange ein Agent auf einen MCP-Tool-Aufruf wartet, ist verschieden: ZCode 30 Sekunden; Cursor und Kimi 60 Sekunden; Codex 5 Minuten; Claude Code, OpenCode, Qoder, CodeBuddy, Grok und ab 0.12 DeepSeek praktisch unbegrenzt. Im offiziellen Build kann `get_delegation_status` (Warten auf das Ergebnis einer delegierten Aufgabe) in einem Aufruf lange warten, und `ask_user_question` (eine Frage an dich) wartet, bis du antwortest; nach Ablauf der Frist wertet der Agent den Aufruf als fehlgeschlagen und macht weiter, die Frage gilt also als unbeantwortet.
- Dieser Build gibt diesen Tools je Agent eine Obergrenze unterhalb seiner Frist: etwa 20 Sekunden bei ZCode, 45 Sekunden bei Cursor, 4 Minuten bei Codex; Agenten ohne Frist bekommen keine, wie im offiziellen Build. Ist die Grenze ohne Ergebnis erreicht, kehrt der Aufruf zurück und sagt dem Agenten, wie er weiter wartet.
- Fragen: Hast du bis dahin nicht geantwortet, bleibt die Fragekarte stehen, und der Agent wartet mit einem neuen Tool weiter, `get_question_answer`; sobald du antwortest, steht die Antwort in der ursprünglichen Fragekarte.
- In „N laufen“ hat jeder Subagent eine Schaltfläche „Stoppen“, und bei zwei oder mehr steht in der Überschrift „Alle stoppen“. Ein Subagent, den du dort stoppst, wird dem Hauptagenten nicht zurückgegeben.
- Delegierte Aufgaben: Ein Aufruf von `get_delegation_status` wartet höchstens bis zur Grenze und liefert dann den aktuellen Stand der Aufgaben. Ist „Hauptagenten wecken, wenn ein Subagent fertig ist“ an, muss der Hauptagent meist gar nicht mehr warten, die Ergebnisse kommen von selbst; siehe „Subagenten wecken den Hauptagenten, wenn sie fertig sind“. Bei der Bildgenerierung ist es genauso; siehe vorheriger Abschnitt.
- Während des Wartens bekommt der Agent alle 10 Sekunden eine Fortschrittsmeldung, sodass Agenten, die ihre Frist bei Fortschritt verlängern, etwa CommandCode, länger warten können.

</details>

<details>
<summary><strong>Nur die Agenten, die du nutzt</strong> – Details</summary>
<br/>

- Es gibt 20 eingebaute Agenten, und der offizielle Build aktiviert alle, ob installiert oder nicht: eine lange Liste in den Einstellungen, eine Auswahl für neue Unterhaltungen voller nicht installierter Agenten (die Unterhaltungsseite installiert nie einen, die Wahl bringt also nichts) und eine Installationsprüfung für jeden bei jedem Öffnen der Einstellungsseite.
- In diesem Build listet Einstellungen → Agenten nur „Meine Agenten“, weiterhin per Ziehen sortierbar. „Hinzufügen“ in der Titelleiste und die Zeile unter der Liste öffnen „Agenten hinzufügen“: nach Name oder Beschreibung suchen, nach installiert / nicht installiert filtern, die hier schon installierten zuerst finden und mehrere auf einmal hinzufügen. Ein nicht installierter wird nach dem Hinzufügen in seinen Details installiert.
- Der Schalter in den Details eines Agenten ist „Meine Agenten“: ausschalten nimmt den Agenten aus der Liste, mit Rückgängig. Es ist die Einstellung „aktiviert“ des offiziellen Builds, daher folgen ihr die Auswahl für neue Unterhaltungen, die Delegation und alles andere.
- Beim Öffnen der Einstellungsseite werden nur „Meine Agenten“ geprüft; jeder andere Agent, wenn du ihn öffnest.
- Solange codeg für einen Agenten noch keine Einstellungen hat (eine neue Installation oder ein eingebauter Agent aus einer späteren Version), aktiviert es ihn nur, wenn er hier als installiert erkannt wird. Als installiert gilt ein Agent, sobald der ACP-Adapter oder die CLI, die codeg startet, vorhanden ist; eine neue Installation hat daher oft keinen, und die Liste beginnt leer: wähle unter „Agenten hinzufügen“. Ein später installierter Agent wird nicht von selbst hinzugefügt, und bestehende Einstellungen ändern sich nie.
- Nach einem Update von einem früheren Build mit nicht installierten Agenten in „Meine Agenten“ bietet ein Hinweis oben in der Liste einmal an, „nur die installierten zu behalten“ oder es so zu lassen (die Wahl wird pro Gerät gemerkt).
- In den Agent-Einstellungen einer neuen Unterhaltung (im Eingabefeld) endet die Agentenliste an der Seite mit einem „+“, das „Agenten hinzufügen“ öffnet. Ist kein Agent aktiviert, öffnet die Schaltfläche des dort angezeigten Hinweises ebenfalls „Agenten hinzufügen“.

</details>

<details>
<summary><strong>Text auf dem Handy per langem Drücken auswählen</strong> – Details</summary>
<br/>

- In der offiziellen Version tragen der ganze Konversationsbereich und das Eingabefeld eigene Kontextmenüs, und langes Drücken mit dem Finger öffnet sie ebenfalls: Hält man eine Antwort etwa 0,7 s gedrückt, erscheint das Konversationsmenü (Neue Konversation, Konversation exportieren, …); unter Android wird zudem das Ereignis abgebrochen, das das lange Drücken sendet, und damit die Wortauswahl des Handys. Über HTTPS öffnet langes Drücken im Eingabefeld dessen eigenes Menü Ausschneiden / Kopieren / Alles auswählen. Die Auswahlgriffe und das Kopiermenü des Handys erscheinen nie, sodass sich Text aus Antworten und aus dem Eingabefeld kaum kopieren lässt.
- Diese Version überlässt langes Drücken mit Finger oder Stift dem Handy: Auswählen, Ziehen der Griffe, Kopieren und Einfügen sind die des Handys. Ein Rechtsklick mit der Maus öffnet weiterhin beide Menüs, auch auf einem Rechner mit Touchscreen.
- In der offiziellen Version sitzt die Blase Text kopieren / Zitieren / Fragen einer ausgewählten Antwort neben der Auswahl, und das Menü des Handys ebenfalls, darüber oder darunter, wie das Handy es entscheidet; eine Seite kann seine Position weder lesen noch ändern, deshalb liegen beide oft übereinander. In dieser Version legt eine Auswahl mit dem Finger diese Schaltflächen und die Zahl der ausgewählten Zeichen unter das Eingabefeld, an die Stelle der Ordner- und Branch-Zeile, bis die Auswahl aufgehoben ist; das Menü des Handys reicht nicht über das Eingabefeld hinaus. Fragen nimmt die Frage direkt in dieser Zeile entgegen. Bei einer Auswahl mit der Maus steht die Blase weiterhin darüber.
- Die Schnellnachrichten aus dem Menü des Eingabefelds gibt es auch unter dem „+“ unten links im Eingabefeld; das Übersetzen einer Nachricht hat eine eigene Schaltfläche.
- Unter iOS hat das Systemmenü für normalen Text auf einer Webseite kein „Alles auswählen“ (nur Textfelder haben es); um eine ganze Antwort zu kopieren, nimm die Kopieren-Schaltfläche darunter.

</details>

<details>
<summary><strong>Server aus dem Web neu starten</strong> – Details</summary>
<br/>

- Auf einem Server bietet die offizielle Version keine Möglichkeit, codeg aus der Webseite neu zu starten: Nach dem Ändern einer Einstellung, die einen Neustart braucht (Darstellung, Sprache, Anbieterliste, Browser-Proxy …), oder wenn der Dienst hängt, muss man sich am Server anmelden und ihn dort neu starten. Beim Wiederherstellen einer Sicherung auf einem Server ist es genauso: Die Wiederherstellung wird erst nach einem Neustart wirksam, aber der Neustart, den sie aufruft, akzeptiert nur ein bereitgestelltes Update und endet deshalb immer mit „Der Dienst konnte nicht neu starten, bitte manuell neu starten“.
- Diese Version ergänzt „codeg neu starten“ unter „Softwareupdate“ in Einstellungen → Systemeinstellungen. „Neu starten“ fragt zuerst nach, und der Dialog sagt, wie viele Konversationen laufen und unterbrochen werden; danach zählt es herunter, wartet, bis der Dienst zurück ist, und lädt die Seite neu. Andere offene Fenster zeigen in ihrer Statusleiste ebenfalls „Neustart …“.
- Der Neustart läuft wie bei einem In-Place-Update: Unter Docker oder dem Supervisor (`--supervise`) startet der Supervisor ihn nach `CODEG_RESTART_DELAY_MS` neu; läuft er für sich allein, startet sich der Prozess an Ort und Stelle neu (systemd und Ähnliche sehen weiterhin denselben Prozess). Ein normaler Neustart kommt nicht in die Probezeit des Updates und löst nie dessen automatisches Zurücksetzen aus. Während ein Update heruntergeladen oder installiert wird, ist kein Neustart möglich.
- Nach dem Wiederherstellen einer Sicherung auf einem Server nutzt „Jetzt neu starten“ im Ergebnisbereich denselben Neustart, sodass die Wiederherstellung von selbst wirksam wird.
- Nur in Server-Versionen: nicht in der Desktop-App und nicht in einem Browser, der mit dem eingebauten Webdienst einer Desktop-App verbunden ist; der Neustart über das Web ist auf Windows-Servern noch nicht verfügbar.

</details>

<details>
<summary><strong>Subagenten machen nach einem Fehler weiter</strong> – Details</summary>
<br/>

- Wenn du in einer Nachricht einen Agenten mit @ erwähnst, übergibt ihm der Hauptagent die Arbeit mit `delegate_to_agent`, und er erledigt sie in seiner eigenen Untersitzung. Im offiziellen Build holt `resume_delegation` nur Teilaufgaben zurück, die abgebrochen oder durch einen Absturz unterbrochen wurden; endet der Durchgang des Subagenten mit einem Fehler (Netz weg, Kontingent oder Ratenlimit erreicht, Anmeldung abgelaufen, Anfrage vom Anbieter abgelehnt, Token-Budget aufgebraucht …), gilt er als „fehlgeschlagen“, und der Hauptagent kann nur eine neue Untersitzung öffnen und von vorn beginnen – der Kontext der halb fertigen Arbeit ist weg.
- Dieser Build behandelt solche Fehler ebenfalls als Unterbrechung: Das Ergebnis der Teilaufgabe sagt, dass Sitzung und Zwischenstand erhalten sind und `resume_delegation` sie fortsetzt, sobald die Ursache behoben ist. Der Hauptagent macht dann in der ursprünglichen Untersitzung unter derselben task_id weiter, und die ursprüngliche Subagent-Karte in der Unterhaltung zeigt wieder ihren Fortschritt.
- So geht's: Wenn das Netz wieder da ist, das Kontingent aufgefüllt oder die Anmeldung erneuert ist, bitte den Hauptagenten, den Subagenten weitermachen zu lassen.
- Eine Aufgabe, die schon vor ihrer Sitzung scheiterte (etwa weil der Agent nicht starten konnte), hat nichts zum Fortsetzen und muss neu delegiert werden. Einer abgeschlossenen Teilaufgabe gibt man mit `continue_delegation` neue Arbeit; siehe „Subagenten arbeiten in ihrem eigenen Worktree“.

</details>

<details>
<summary><strong>Gruppierte Einstellungen</strong> – Details</summary>
<br/>

- Die Navigation ist unter fünf Überschriften gruppiert (Grundlagen, Agenten, Inhalte, Steuerung, Verbindungen & Wartung); Seiten und Reihenfolge entsprechen der offiziellen Version.
- Darstellung, Allgemein, Systemeinstellungen, Versionskontrolle und Übersetzung fassen zusammengehörige Einstellungen auf einer Karte mit Gruppennamen darüber zusammen; eine Einstellung mit nur einem Schalter oder Auswahlfeld ist eine Zeile: Name und Beschreibung links, Bedienelement rechts. Darstellung wird von zwölf Karten zu drei Gruppen; in der Versionskontrolle wandert „Konto hinzufügen“ in die Kopfzeile des jeweiligen Abschnitts.
- Jede Seite beginnt mit Titel und einzeiliger Beschreibung; der Proxy-Schalter ist ein Schalter wie überall; auf dem Handy rutscht ein Auswahlfeld oder Button, der nicht passt, unter die Beschreibung; in breiten Browserfenstern werden Formularseiten in der Breite begrenzt und zentriert.

</details>

<details>
<summary><strong>Subagenten wecken den Hauptagenten, wenn sie fertig sind</strong> – Details</summary>
<br/>

- Im offiziellen Build kann der Hauptagent, nachdem er einen Subagenten losgeschickt hat, nur selbst mit `get_delegation_status` nachsehen: entweder blockierend warten oder ab und zu nachfragen. Sobald er seinen Durchgang beendet, sagt ihm niemand, dass der Subagent fertig ist – das erfährt er erst, wenn du ihn mit einer neuen Nachricht ans Nachsehen erinnerst.
- Dieser Build gibt das Ergebnis an den Hauptagenten zurück, sobald ein Subagent fertig ist (oder unterwegs an einem Fehler stehen bleibt):
  - Hauptagent frei: Nach 2 Sekunden (gleichzeitig fertige werden zu einer Meldung zusammengefasst) startet von selbst ein neuer Durchgang, und der Hauptagent macht mit den Ergebnissen weiter;
  - Hauptagent mitten in einem Durchgang: Claude Code, Codex, DeepSeek, Devin, Grok und Kiro bekommen sie direkt in diesem Durchgang, andere Agenten (einschließlich Antigravity mangels sofortiger Bestätigung) in einem neuen, der nach dessen Ende von selbst startet;
  - Du schickst gerade eine Nachricht: Die Ergebnisse gehen mit ihr.
- In der Unterhaltung erscheint eine Zeile „Ergebnisse der Teilaufgaben zurückgegeben“ mit dem jeweiligen Subagenten, ob er fertig wurde oder fehlschlug und wie lange er brauchte; aufgeklappt zeigt sie eine Zusammenfassung jedes Ergebnisses und „Sitzung öffnen“. Was mit deiner Nachricht mitging, steht darunter als „N Teilaufgaben-Ergebnisse angehängt“. Diese Zeile schickt codeg an den Hauptagenten: Sie wird nicht als deine Worte an Chat-Kanäle weitergegeben und nicht für den Sitzungstitel verwendet.
- Ergebnisse, die der Hauptagent schon selbst über `get_delegation_status` oder `cancel_delegation` abgeholt hat, werden nicht noch einmal geschickt; Teilaufgaben, die der Hauptagent oder du abgebrochen habt, gar nicht.
- Ein Klick auf Stopp hält nur den Durchgang des Hauptagenten an; seine laufenden Subagenten arbeiten weiter, wie im offiziellen Build (seit 0.50.0 stoppt eine Unterbrechung des Hauptagenten seine Subagenten nicht mehr). Subagenten hältst du mit „Stoppen“ oder „Alle stoppen“ in „N laufen“ an. Nachdem du den Hauptagenten gestoppt hast, nachdem sein Durchgang mit einem Fehler endet (Ratenlimit, Netz weg …) und nach 20 automatischen Fortsetzungen in Folge startet kein neuer Durchgang mehr von selbst: Die Ergebnisse der Subagenten (auch solche, die schon fertig, aber noch nicht zugestellt waren) warten auf deine nächste Nachricht, und ein Hinweis neben „N laufen“ sagt das.
- Der Schalter ist „Hauptagenten wecken, wenn ein Subagent fertig ist“ unter Einstellungen → Zusammenarbeit → Multi-Agent-Zusammenarbeit → Allgemein, standardmäßig an, und gilt für Sitzungen, die danach starten; aus, ist es wie im offiziellen Build: Der Hauptagent muss selbst nachsehen.

</details>

<details>
<summary><strong>Subagenten arbeiten in ihrem eigenen Worktree</strong> – Details</summary>
<br/>

- Im offiziellen Build arbeiten alle Subagenten im Arbeitsordner des Hauptagenten; schickt er zwei gleichzeitig los, um Code zu ändern, bearbeiten sie dieselben Dateien. Das Modell steht vorher im @-Assistenten oder in den Einstellungen fest, und der Hauptagent kann es nicht je Aufgabe wählen. Soll nach dem Ende eines Subagenten noch etwas geändert werden, braucht es eine neue Sitzung, in der alles noch einmal erklärt wird.
- Dieser Build gibt `delegate_to_agent` drei weitere Parameter:
  - `isolation: "worktree"`: Der Subagent arbeitet in einem neuen Git-Worktree auf dem Branch `delegate/<id>`, angelegt vom Commit, auf dem der Hauptagent gerade steht; nicht committete Änderungen des Hauptagenten sind nicht darin, darauf weist die Antwort auf die Delegation hin. Der Worktree liegt im „Worktree-Verzeichnis“ der „To-dos“ (ist keins gesetzt, neben dem Repository), in einem Ordner namens `<repo>-delegate-<id>`. Ist der Subagent fertig, nennt sein Ergebnis Pfad, Branch und was sich geändert hat; der Hauptagent prüft es und mergt mit Git oder überlässt es dir. Funktioniert nur in einem Git-Repository mit mindestens einem Commit.
  - `model` und `config`: Modell und Optionen nur für diese Delegation (etwa `{"reasoning_effort": "high"}`), über die Standards aus dem @-Assistenten oder den Einstellungen gelegt; nicht angegebene Optionen bleiben, wie sie sind. Nach dem Start des Subagenten werden sie mit den Optionen abgeglichen, die er tatsächlich anbietet: Passt eine nicht, darf er nicht loslegen, und der Hauptagent erfährt, was zur Wahl steht; Optionen, die er gar nicht hat, werden ignoriert, und die Antwort sagt das.
- Neues Tool `continue_delegation`: gibt einer beendeten (fertigen, fehlgeschlagenen oder abgebrochenen) Teilaufgabe neue Arbeit in ihrer ursprünglichen Untersitzung; Kontext, Arbeitsordner, Modell und Optionen bleiben, und das Ergebnis kommt ebenso zum Hauptagenten zurück. Jeder Nachtrag ist eine neue Runde mit neuer task_id. Abgrenzung zu `resume_delegation`: resume setzt fort, was mittendrin abgebrochen ist; continue legt nach, wenn es fertig ist.
- Die Zeile der Delegation trägt hinter dem Titel Labels für Modell, Branch und „Runde N“; aufgeklappt zeigt sie Modell, Optionen und den Stand des Worktrees (von welchem Commit angelegt, wie viele Dateien geändert). „Öffnen“ öffnet den Worktree im Arbeitsbereich (Änderungen ansehen, committen und mergen geht dort), „Worktree entfernen“ entfernt ihn, auf Wunsch samt Branch.
- Worktrees werden nicht automatisch entfernt. Beim Löschen einer Untersitzung, die einen benutzt hat, bietet die Rückfrage zusätzlich „Auch den Worktree entfernen“ an; sind darin nicht committete Änderungen, ist das standardmäßig nicht angehakt und nennt ihre Anzahl.

</details>

<details>
<summary><strong>Jederzeit einwerfen</strong> – Details</summary>
<br/>

- Im offiziellen Build reiht Enter die Nachricht ein, während der Agent antwortet; der Einwurf steckt hinter dem kleinen Pfeil neben Senden und landet nur bei Agenten mit nativem Einwurf (Claude Code, Codex, DeepSeek ab 0.14.0, Devin, Antigravity ab 1.5.0) direkt in der Runde. Andere Agenten nutzen standardmäßig aktives „Live-Feedback (Steuerung)“ und bekommen nur eine Notiz, die sie vielleicht lesen, wenn sie nachsehen. Die Warteschlange lebt im aktuellen Browser und ist nach dem Neuladen weg, und nach einem Stopp geht die nächste wartende Nachricht sofort raus.
- Dieser Build folgt T3 Code:
  - Die Sendetaste: Stopp bei leerem Eingabefeld; mit Inhalt zeigt das Symbol, was ein Klick tut – einwerfen (↱) oder einreihen (Liste +). Mit gedrückter ⌘/Ctrl-Taste wechselt das Symbol, und ⌘/Ctrl-Klick tut das andere; auf dem Handy wählt langes Drücken auf Senden das andere für diese Nachricht.
  - Einwerfen ist Standard; „Senden, während der Agent antwortet“ unter Einstellungen → Allgemein → Tabs & Eingabe stellt auf Einreihen um, nur auf diesem Gerät.
  - Tasten (änderbar unter Einstellungen → Tastenkürzel): Enter sendet auf die Standardart; ⌘/Ctrl+Enter auf die andere; ⌘/Ctrl+Shift+Enter wirft die älteste wartende Nachricht ein; Alt+↑ mit dem Cursor am Anfang des Eingabefelds bearbeitet die neueste wartende.
  - Slash-Befehle werden immer eingereiht, ebenso ein Einwurf, während der Agent seinen Kontext verdichtet.
- Wie ein Einwurf ankommt: Claude Code, Codex, DeepSeek ab 0.14.0, Devin, Grok, Kiro (nur Text) und Antigravity ab 1.5.0 nehmen ihn in die laufende Runde auf und lesen ihn nach dem aktuellen Schritt. Bei allen anderen Agenten wird die Runde abgebrochen und in derselben Sitzung mit deiner Nachricht neu begonnen: Die abgebrochene Antwort wird zu „Durch Einwurf abgebrochener Versuch“ zusammengeklappt, der laufende Schritt geht verloren, delegierte Subagenten arbeiten weiter. Grok ohne nativen Einwurf reiht nur ein (sein Abbruch beendet auch das laufende Werkzeug).
- Eine eingeworfene Nachricht ist mit „Einwurf“ markiert, unterwegs mit „Einwurf · wartet aufs Lesen“; die Markierungen bleiben nach dem Neuladen.
- Die Warteschlange liegt auf dem Server: Alle Fenster und Geräte sehen dieselbe, und sie übersteht Neuladen und Neustarts. Am Computer erscheint sie als gestrichelte Blasen am Ende des Gesprächs, auf dem Handy über dem Eingabefeld; jede Nachricht lässt sich sofort senden (in die laufende Runde, oder als neue Runde, wenn nichts läuft), bearbeiten, entfernen und per Ziehen umsortieren. Der Server sendet die nächste, wenn eine Runde normal endet – auch wenn alle Browser geschlossen sind – und nimmt noch nicht zugestellte Ergebnisse von Teilaufgaben mit.
- Stopp, eine Runde, die mit einem Fehler endet (Ratenlimit, Netzwerk …), oder ein Serverneustart pausiert die Warteschlange: Über dem Eingabefeld erscheint „Warteschlange pausiert“ mit „Fortsetzen“; Fortsetzen, Enter im leeren Eingabefeld oder eine neue Nachricht geben sie frei. Ein Einwurf, der beim Stopp noch unterwegs war, wird als nicht zugestellt gemeldet – mit einer Schaltfläche, die ihn ins Eingabefeld zurücklegt.
- Das „Live-Feedback“ (Notizen) des offiziellen Builds ist entfallen: kein Schalter in den Einstellungen, und Agenten bekommen das Werkzeug `check_user_feedback` nicht mehr; das offizielle Werkzeug `steer_delegation` sendet nur an laufende Subagenten mit nativem Einwurf.

</details>

<details>
<summary>Details zu <strong>Kompakte Gesprächsansicht im T3-Stil</strong></summary>
<br/>

- <strong>Standardmäßig aktiv, jederzeit umkehrbar</strong>: Unter Einstellungen → Erscheinungsbild → Gesprächsstil lässt sich ohne Neustart zwischen „Kompakt (T3-Stil)“ und „Zeitleiste (klassisch)“ wechseln (lokal pro Gerät gespeichert).
- <strong>Live-Zeile &amp; Auto-Einklappen</strong>: Während der Agent arbeitet, ist „Arbeitet seit Xs“ eine Zeitzeile mit durchlaufendem Lichtschimmer; jede fertige Gruppe von Tool-Aufrufen wird zu einer Zusammenfassungszeile („2 Dateien gelesen, einmal gesucht“), Text dazwischen bleibt an seinem Platz, und der laufende Schritt bekommt eine eigene schimmernde Zeile – ein Klick öffnet diese Gruppe. Am Ende wird dieselbe Zeile an Ort und Stelle zu „Xs gearbeitet ›“ und alles vor der Antwort klappt darunter ein; aufgeklappt erscheinen wieder die Zusammenfassungszeilen, und jede Gruppe zeigt ihre Schritte in einer kurzen, eigenständig scrollenden Box mit weichen Rändern. Beim Auf- und Zuklappen bleibt die angeklickte Zeile, wo sie ist. Unbehobene Fehler, ausstehende Freigaben, Rückfragen, Pläne, laufende Sub-Agents und erzeugte Bilder bleiben immer außerhalb; eine Runde, die du während des Laufs geöffnet hast, bleibt offen.
- <strong>Vier Tool-Sichtbarkeitsstufen</strong>: Alle anzeigen, Erfolgreiche ausblenden, Alle ausblenden und Zen-Modus — in den Einstellungen oder im „…“-Menü der Kopfzeile.
- <strong>Änderungsbaum &amp; Diff-Panel</strong>: Zusammengefasste Ordnerketten, bis 8 Dateien standardmäßig geöffnet, ab 250 Zeilen virtualisiert; Klick öffnet das Diff-Panel, neue HTML-/Markdown-/Bilddateien lassen sich inline voranzeigen, und Bearbeitungszeilen öffnen ebenfalls direkt den Diff.
- <strong>Dateikarten für Antigravity</strong>: In der kompakten Ansicht und in der Zeitleiste lassen sich Lesevorgänge mit Inhalt und Zeilennummern aufklappen. Neue Dateien zeigen ihren Inhalt, Überschreiben, Anhängen und Bearbeiten den tatsächlichen Vorher-nachher-Vergleich. Gespeicherte Diffs bleiben beim erneuten Öffnen verfügbar. Ältere Verläufe ohne ursprünglichen Inhalt zeigen keinen Vergleich.
- <strong>Ruhigere Blasen &amp; Hover-Fußzeile</strong>: Aufeinanderfolgende Nutzernachrichten gruppieren sich dicht, Bilder sitzen als Collage in der Blase, Klappgrenze 22rem, Hover zeigt Zeit, Kopieren sowie das offizielle direkte Bearbeiten und Neu-Senden (bei Agenten mit Rewind). Die Antwort-Fußzeile erscheint erst bei Hover (letzte Antwort dauerhaft); tok/s ist standardmäßig aus. Neue Nachrichten werden 24px unter dem oberen Rand verankert.
- <strong>Minimap, Volltextsuche, Zitate &amp; Karbon-Theme</strong>: Desktop-Minimap am Rand mit Hover-Vorschau, ⌘/Ctrl+F durchsucht den gesamten Verlauf inkl. ungeladener Runden und klappt Treffer automatisch auf, Zitate werden als anklickbare Rücksprung-Karten gerendert (2s Highlight), Codeblöcke erhalten Umbruch-Schalter und „Im Terminal ausführen“ (fügt nur ein, führt nicht aus), plus das tiefschwarze Theme „Karbon“.

</details>

<details>
<summary><strong>Schneller Fernzugriff übers Internet</strong> – Details</summary>
<br/>

- Über eine öffentliche Verbindung mit hoher Latenz und Paketverlust fühlt sich der offizielle Build träge an: Gestreamter Text geht als ein WebSocket-Frame pro kleinem Stück raus, und jeder Frame wartet auf die Bestätigung des vorigen (Nagle), sodass der Text in Klumpen im Halbsekundentakt ankommt. Ein einziges verlorenes Paket lässt die Standard-Überlastkontrolle die Senderate halbieren, sodass die 1,9 MB Skripte beim ersten Laden über zwanzig Sekunden brauchen. Ein Neuverbinden holt den ganzen Snapshot der Konversation noch einmal. Screenshots stecken als base64 in der Konversation und werden bei jedem Öffnen vollständig übertragen. Beim Öffnen einer Konversation parst der Server dasselbe Transkript dreimal. Wer eine Konversation verlässt, trennt ihren Agenten, und beim Zurückwechseln wird neu verbunden und alles neu geladen.
- Was dieser Build erreicht (simulierte Verbindung: 368 ms Round-Trip, 7 % Paketverlust, geskripteter Agent; eine Konversation mit 150 Runden und 10 Screenshots):

  |  | Offizieller Build | Dieser Build |
  | --- | --- | --- |
  | Erstes Öffnen bis zum Tippen | 24,8 s | 8–14 s |
  | Neuladen bis zum Tippen | 2,7 s | 1,1–1,2 s |
  | Lange Konversation öffnen bis zur letzten Runde | 12,3 s | 0,8 s |
  | Zurück zu einer gerade gesehenen Konversation | 6,3 s (lädt alles neu) | 0,2 s |
  | Abstand zwischen Textaktualisierungen beim Antworten (Median / 95. Perzentil) | 366 / 460–731 ms | 34–38 / 66–100 ms |

- Verbindung: Der Server schaltet Nagle ab und nutzt die BBR-Überlastkontrolle (Paketverlust gilt nicht mehr als Überlast), und er hält die Warteschlange ungesendeter Daten im Kernel klein, damit ein Heartbeat nie hinter einem großen Datenblock wartet. Der WebSocket bekommt das Subprotokoll `codeg-events.v2`: Gestreamter Text wird alle 100 ms zu einem Frame zusammengefasst, große Frames werden komprimiert und aufgeteilt. Die Seite prüft alle 5 Sekunden und wertet erst 15 Sekunden Stille als Verbindungsabbruch; dann verbindet sie sofort neu und bekommt nur die verpassten Ereignisse. Steht die Verbindung innerhalb von 8 Sekunden wieder, erscheint kein Hinweis, und ein Ausfall von 3 oder 8 Sekunden braucht gar kein Neuverbinden. Die Desktop-App nutzt v2 ebenfalls, wenn sie mit einem entfernten Server verbunden ist.
- Konversation öffnen: Screenshots werden getrennt und bei Bedarf geladen, zuerst als Vorschaubild, und einmal gesehen nicht erneut heruntergeladen. Tool-Ausgaben über 24 KB kommen zunächst nur mit Anfang und Ende, der volle Text wird beim Aufklappen geholt. Der erste Bildschirm holt nur die neuesten Runden, nach Größe bemessen. Der Server cacht geparste Claude-Code-Konversationen und parst nur neu, wenn sich das Transkript ändert.
- Konversation wechseln: Beim Verlassen einer Konversation wird ihr Agent geparkt statt getrennt, und beim Zurückwechseln geht es direkt mit ihm weiter. Drücken oder Überfahren einer Konversation in der Seitenleiste startet schon das Laden. Geparkte Agenten belegen Speicher, daher behält der Server höchstens 6 untätige und trennt darüber hinaus die am längsten ungenutzten.
- Start: Statische Dateien mit Hash im Namen werden dauerhaft gecacht; Neuladen führt direkt in den Arbeitsbereich; die 20 Anfragen, die der Start braucht, werden zu einer zusammengefasst und abgeschickt, bevor die Skripte der Seite fertig geladen sind.
- Umgebungsvariablen des Servers (selten nötig):

  | Variable | Standard | Wirkung |
  | --- | --- | --- |
  | `CODEG_WS_COALESCE_MS` | `100` | Zeitfenster, in dem gestreamter Text zu einem Frame zusammengefasst wird (ms, höchstens 1000; `0` fasst nicht zusammen) |
  | `CODEG_TCP_CONGESTION` | `bbr` | Überlastkontrolle für Webverbindungen; fehlt sie im Kernel, gilt der Systemstandard; leer oder `off` ändert nichts |
  | `CODEG_TCP_NOTSENT_LOWAT` | `65536` | Höchstzahl ungesendeter Bytes, die der Kernel pro Verbindung hält; `0` ohne Grenze |
  | `CODEG_ACP_MAX_IDLE_CONNECTIONS` | `6` | Wie viele untätige geparkte Agenten bleiben; `0` ohne Grenze (untätige werden weiterhin nach Zeit freigegeben) |
  | `CODEG_ACP_IDLE_HOLD_GRACE_SECS` | `90` | Sekunden ohne Zugriff, bis ein geparkter Agent als untätig gilt |
  | `CODEG_DETAIL_CACHE_ENTRIES` | `6` | Wie viele geparste Claude-Code-Konversationen gecacht werden; `0` schaltet den Cache ab |

</details>

<details>
<summary><strong>Schaltflächen reagieren sofort, Antworten laufen gleichmäßig</strong> – Details</summary>
<br/>

- Im offiziellen Build wartet jede Schaltfläche auf die Antwort des Servers: Bei 368 ms Round-Trip braucht die Karte einer freigegebenen Berechtigung 0,4 s, bis sie verschwindet, Umbenennen und Löschen eine halbe Sekunde, und Stopp zeigt nicht, ob der Klick angekommen ist. Eine Anfrage, die unterwegs verloren geht, schlägt einfach fehl. Wenn das Netz stockt, springen Antworten schubweise.
- Dieser Build:
  - Umbenennen, Löschen, Anheften, Status, Farbe, Alias und Standard-Agent eines Ordners, Ordner aus dem Arbeitsbereich entfernen, Berechtigungen freigeben, Fragen beantworten und Pläne genehmigen: Die Änderung geschieht lokal und ist im Moment des Klicks sichtbar. Lehnt der Server ab und zeigt der Bildschirm noch deine Änderung, wird sie mit Hinweis zurückgenommen; ein Modell oder eine Option, die nicht übernommen wurde, springt ebenfalls auf den vorigen Wert zurück.
  - Ihre Anfragen werden bei einem Netzwerkfehler bis zu zweimal wiederholt. Anfragen, die etwas anlegen – eine Nachricht senden, eine neue Konversation, Einwurf, Einreihen –, tragen einen Idempotenzschlüssel: Der Server führt eine Wiederholung nur einmal aus und antwortet mit dem ersten Ergebnis, sodass keine Nachricht und keine Konversation doppelt entsteht.
  - Stopp dreht sich, sobald du klickst. Es stoppt nur die Runde, für die du geklickt hast: Ist sie schon zu Ende und die nächste wartende Nachricht gestartet, läuft diese weiter.
  - Ein gewechselter Modus geht mit der Nachricht mit, das spart einen Round-Trip.
  - Einwerfen und Einreihen leeren das Eingabefeld sofort; eine Nachricht, die nicht ankam, kommt zurück ins Eingabefeld, samt Bildern und Zitaten.
  - Eine Konversation anlegen oder verzweigen lädt nicht mehr die ganze Konversationsliste neu.
- Gemessen (gleiche Verbindung): Berechtigung freigegeben bis Karte weg 0,42 s → 5 ms; Umbenennen 0,49 s → 0,06–0,09 s; Löschen 0,45 s → 0,07–0,2 s; Stopp reagiert 0,46 s → 0,03–0,07 s.
- Gleichmäßiger Text: Bei langsamer Verbindung wird eine Antwort in dem Tempo gezeigt, in dem sie zuletzt ankam, etwas dahinter. Wie weit dahinter, richtet sich nach der längsten jüngsten Stockung dieser Verbindung (höchstens 1,5 s). Bei flüssiger Verbindung wird nichts zurückgehalten, wie bisher. Bevor eine Tool-Karte, eine Berechtigungsanfrage oder das Ende der Runde erscheint, wird alles Zurückgehaltene zuerst gezeigt, die Reihenfolge bleibt also gleich. Gemessen auf derselben Verbindung: Median des Abstands zwischen Textaktualisierungen 100 → 34–38 ms, 95. Perzentil 190–214 → 66–100 ms. Abschalten unter Einstellungen → Darstellung → Gestreamten Text gleichmäßig anzeigen; gilt nur für dieses Gerät.

</details>

<details>
<summary><strong>Läuft sichtbar weiter, wenn Claude Code von selbst weitermacht</strong> – Details</summary>
<br/>

- Die offizielle Version streamt selbst gestartete Durchgänge von Codex (seit 0.51.0, z. B. `/goal`-Fortsetzungen), Kimi Code (seit 0.52.0) und Grok, aber ein Durchgang, den Claude Code nach einem Hintergrundbefehl (`run_in_background`), einem Monitor oder einem Hintergrund-Sub-Agent startet, ließ die Unterhaltung weiter als abgeschlossen (Prüfung) erscheinen — ohne Stopp-Button und ohne Abschlussmeldung.
- Dieser Build behandelt selbst gestartete Claude-Code-Durchgänge wie reguläre Durchgänge: Die Unterhaltung wechselt auf „In Arbeit“, Tab und Seitenleiste zeigen sie als laufend und das Eingabefeld bietet Stopp; am Ende folgen Prüfstatus, Benachrichtigung und das Absenden wartender Nachrichten.
- Der Inhalt wird wie bisher live aus dem Claude-Code-Transkript gelesen. Der Stopp-Button in der Hintergrundaufgaben-Zeile wirkt wie der im Eingabefeld. Erfordert claude-agent-acp 0.97.0 oder neuer (0.118.1 enthalten).
- Eine Nachricht während dieses Durchgangs beendet ihn zuerst und übergibt sie an Claude Code, das sie in den laufenden Durchgang übernimmt.
- Bei selbst gestarteten Codex-, Grok- und Kimi-Code-Durchgängen setzt die offizielle Version nur die Verbindung auf laufend; dieser Build schaltet zusätzlich den Unterhaltungsstatus auf „In Arbeit“, damit Seitenleiste und Tableiste synchron bleiben.

</details>

<details>
<summary><strong>Mac-Updates ohne wiederholte Schlüsselbundabfragen</strong></summary>
<br/>

- Beim ersten Update kann macOS um Erlaubnis bitten, alte Zugangsdaten zu kopieren. Die Originale bleiben unverändert. Gib abgelehnte oder nicht lesbare Einträge in den gewohnten Einstellungen erneut ein oder melde dich erneut an.
- Die verschlüsselte Datenbank und ihr separater Schlüssel sind auf den aktuellen macOS-Benutzer beschränkt und weder Teil der Codeg-Sicherung noch der Konfigurationssynchronisierung. Programme, die unter demselben Benutzer laufen und beide Dateien lesen können, können auf die Zugangsdaten zugreifen. Andere Plattformen, Modellanbieter-Einstellungen und Agentenanmeldungen bleiben unverändert.

</details>

<details>
<summary><strong>Zu einem anderen Agenten verzweigen</strong></summary>
<br/>

- Öffne das Kontextmenü der Unterhaltung in der Seitenleiste und wähle „Zu einem anderen Agenten verzweigen“. Codeg erstellt eine eigene Sitzung im nativen Format des Zielagenten und öffnet sie mit den bisherigen Nachrichten. Das Eingabefeld bleibt leer und die nächste Nachricht setzt den Verlauf fort.
- Die ursprüngliche Unterhaltung, das Arbeitsverzeichnis und die Änderungen ohne Commit bleiben erhalten. Die Abzweigung enthält gespeicherte Nachrichten von Benutzer und Assistent sowie übertragbare Bilder. Im Verlauf der Abzweigung bleiben die Tool-Karten des Originals erhalten. Der Zielagent erhält die Tool-Protokolle als Text, ältere nur mit Anfang und Ende. Signierte Schlussfolgerungen, laufende Aufgaben, Warteschlange und Freigaben bleiben beim Original.
- Die Abzweigung läuft im Hintergrund mit Fortschritt und Abbruchmöglichkeit. Bei einer langen Sitzung mit lesbarer Verdichtungszusammenfassung setzt der Zielagent mit dieser und den späteren Nachrichten fort. Der vollständige Verlauf bleibt verfügbar.
- [Anleitung zum Verzweigen zwischen Agenten auf Chinesisch](../cross-agent-forks.md)

</details>

### Übernommene Funktionen aus dem Originalprojekt

<table>
  <tr>
    <td width="50%" valign="top">🧩 <strong>Erweiterungen</strong><br/>Verwalte zusätzliche Ansichten, Themes, Befehle und Agentenwerkzeuge in Harness.</td>
    <td width="50%" valign="top">🤖 <strong>Persönliche Assistenten</strong><br/>Assistenten mit eigenen Einstellungen und Gedächtnis können Aufgaben delegieren, Pull Requests verfolgen und den Fortschritt zusammenfassen.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">📡 <strong>Fernzugriff und Relays</strong><br/>Einstellungen → Fernzugriff bündelt den Webdienst (Direktzugriff) und Relays auf einer Seite: Ein Handy oder ein anderer Computer erreicht diesen über das gehostete SpaceRing-Relay oder ein eigenes, per QR-Code gekoppelt und ohne öffentliche IP.</td>
    <td width="50%" valign="top">📱 <strong>Handy-Oberfläche</strong><br/>Handys und Tablets öffnen standardmäßig eine eigene <code>/mobile</code>-Oberfläche: unten die Tabs Sitzungen, Assistent, Aufgaben und Einstellungen, Einstellungen fürs Handy neu angeordnet und auf einem breiten Tablet Liste und Detail nebeneinander.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🏝️ <strong>Insel-Layout auf dem Desktop</strong><br/>Der Desktop-Arbeitsbereich besteht aus abgerundeten Inseln, mit kompaktem oder großzügigem Abstand über „Inselabstand“ unter Einstellungen → Darstellung; der Eckenradius-Regler wirkt jetzt auf alle Ecken. Ungelesene Unterhaltungen zeigen in der Seitenleiste ein blaues Symbol, die Statusleiste blendet bei Platzmangel ihre Beschriftungen aus, und die Seite für eine neue Unterhaltung zeigt die Moduskarten „Code-Entwicklung / Büroarbeit“ nicht mehr.</td>
  </tr>
</table>

<details>
<summary><strong>Erweiterungen</strong></summary>

Erweiterungen sind standardmäßig aktiv. Du kannst sie unter den experimentellen Funktionen in Einstellungen → Allgemein abschalten. Prüfe vor der Installation die Quelle und die Berechtigungen. Die Hooks arbeiten mit der serverseitigen Nachrichtenwarteschlange dieses Builds, die sich weiterhin anhalten und fortsetzen lässt.

- [Erweiterungen](../extensions.md)
- [SDK](https://docs.codeg.app/reference/extensions/)

</details>

<details>
<summary><strong>Persönliche Assistenten</strong></summary>

Assistenten mit eigenen Einstellungen und Gedächtnis können Aufgaben delegieren, Pull Requests verfolgen und den Fortschritt zusammenfassen.

- [Persönliche Assistenten](https://docs.codeg.app/guide/assistants)
- [Einstellungen](https://docs.codeg.app/guide/assistant-preferences)

</details>

<details>
<summary><strong>Fernzugriff und Relays</strong></summary>

- Standardmäßig aus. Das gehostete SpaceRing-Relay (<code>relay.codeg.app</code>) wird erst genutzt, wenn du dich unter Einstellungen → Fernzugriff bei einem SpaceRing-Konto anmeldest und eine Region wählst; du kannst auch nur ein eigenes Relay verwenden ([Anleitung zum Hosten](../relay-hosting.md)). Ein Relay leitet nur Ende-zu-Ende-verschlüsselten Verkehr weiter und kann ihn nicht lesen.
- Ein neues Gerät scannt einen QR-Code oder fügt einen Kopplungslink ein und kommt erst hinein, nachdem du auf diesem Computer den Code verglichen und es zugelassen hast; ein über ein Relay verbundenes Gerät kann den Fernzugriff selbst nicht verwalten. Der Direktzugriff gibt jetzt jedem Browser ein eigenes Token, und du kannst sie in der Geräteliste einzeln entfernen.
- Die Transportoptimierungen dieses Builds (komprimierte, aufgeteilte Event-Frames, gebündelte Anfragen, sofort reagierende Schaltflächen) funktionieren auch durch den Relay-Tunnel.
- Das Ursprungsprojekt veröffentlicht außerdem native Apps für iOS/Android und ein Push-Gateway. Dieses Repository veröffentlicht diese Apps nicht und behält seine eigene Signierung und Update-Adressen; ihr Code bleibt mit der Synchronisierung im Repository und gehört nicht zu den Desktop- oder Server-Builds.

</details>

<details>
<summary><strong>Handy-Oberfläche</strong></summary>

- Ein Browser auf Handy oder Tablet landet standardmäßig auf <code>/mobile</code>; der Desktop-Arbeitsbereich bietet den Wechsel mit einem einzeiligen Banner an. Jede Einstellungsseite öffnet sich im Tab „Einstellungen“ des Handys, auch die Seiten „Übersetzung“ und „Bildgenerierung“ dieses Builds.
- Die Tabs der Handy-Oberfläche werden nicht in die gemeinsamen geöffneten Tabs geschrieben und ändern daher nie die Tabs auf deinem Computer; „Konversationstabs fensterübergreifend synchronisieren“ betrifft nur Desktop-Fenster.
- Die Handy-Bedienung, die dieser Build der Web-Oberfläche hinzugefügt hat (Text per langem Drücken auswählen, Einwerfen und Einreihen, die vorgeschlagene nächste Nachricht), funktioniert dort weiter. Die vorgeschlagene nächste Nachricht wird jetzt am Computer wie am Handy mit der Leertaste (oder Tab) übernommen.

</details>

<details>
<summary><strong>Agentenupdates und Korrekturen</strong></summary>

Der Claude-Code-Adapter steigt auf 0.118.1 und der Codex-Adapter auf 2.16.1; Antigravity 1.6.1, OpenCode 2.6.6, Cline, Hermes, CodeBuddy, Grok, Qoder, ZCode und Command Code sind ebenfalls aktualisiert, und Bilder in Prompts werden bei Kimi Code 2.10.1 und Cursor korrekt zurückgelesen. Die Umgebungsvariablen-Schalter eines benutzerdefinierten Agenten richten sich jetzt nach der CLI, die er tatsächlich ausführt, und TRAE CLI bekommt im Eingabefeld einen Schalter für den Max-Modus (1M Kontext). Weitere Korrekturen: Ein Passwortfeld unter macOS sperrt keine CJK-Eingabemethoden mehr; ein Mittelklick unter Linux fügt die PRIMARY-Auswahl ein; UTF-8-Zeichen, die über mehrere Terminal-Lesevorgänge verteilt sind, werden nicht mehr verstümmelt; Abfragen mehrerer delegierter Aufgaben werden in einer Zeile zusammengefasst; und persönliche Assistenten beenden keine Runde mehr, während Hintergrundarbeit läuft, und ziehen nicht mehr gültige Freigabeanfragen zurück.

</details>

### Veröffentlichung

|  | Diese Version | Offizielle Version |
| --- | --- | --- |
| Downloads und Updates | [Releases](https://github.com/keh4l/codeg/releases) dieses Repositorys, mit dem eigenen Schlüssel dieses Forks signiert | Releases von [spacering-net/codeg](https://github.com/spacering-net/codeg/releases) |
| Version | Eigenständige Versionsnummern nach `0.53.0-1` | z. B. `0.33.0` |
| macOS-Notarisierung | Nein; beim ersten Start einmal erlauben (siehe [Installation](#installation)) | Ja |
| Docker-Image | Nein | Ja |

Updates wechseln nie die Seite: Diese Version aktualisiert sich nie auf ein offizielles Release, und eine offizielle Version nie auf diese. Der Branch `main` dieses Repositorys ist der Hauptzweig für Entwicklung und Releases.

## Installation

### Desktop

Lade den neuesten Installer unter [Releases](https://github.com/keh4l/codeg/releases/latest) herunter:

| System | Installer |
| --- | --- |
| macOS (Apple Silicon oder Intel) | `.dmg` |
| Windows (x64 oder ARM64) | `-setup.exe` |
| Linux | `.deb`, `.rpm` oder `.AppImage` |

Sie wird als dieselbe App wie das offizielle Codeg installiert: Sie ersetzt es und behält deine Unterhaltungen und Einstellungen.

> [!NOTE]
> Wenn macOS beim ersten Start meldet, die App sei beschädigt oder könne nicht geöffnet werden, führe einmal Folgendes aus oder erlaube sie unter Systemeinstellungen → Datenschutz & Sicherheit:
>
> ```bash
> xattr -cr /Applications/codeg.app
> ```

### Server

Linux oder macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/keh4l/codeg/main/install.sh | bash
CODEG_STATIC_DIR=/usr/local/share/codeg/web codeg-server
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/keh4l/codeg/main/install.ps1 | iex
$env:CODEG_STATIC_DIR="$env:LOCALAPPDATA\codeg\web"; codeg-server
```

Beide installieren aus den Releases dieses Repositorys, und auch der eingebaute Updater des Servers nutzt sie.

### Zurück zur offiziellen Version

> [!WARNING]
> Sichere zuerst deine Codeg-Daten. Diese Version fügt Datenbankmigrationen hinzu, die die offizielle Version nicht hat (etwa die Tabellen der Übersetzung), und eine offizielle Version startet mit denselben Daten möglicherweise nicht.

## Dokumentation

Funktionen, Konfiguration und Nutzung beschreiben das offizielle [README](https://github.com/spacering-net/codeg/blob/main/docs/readme/README.de.md) und [docs.codeg.app](https://docs.codeg.app). Sie beziehen sich auf die offizielle Version; die Unterschiede stehen oben.

## Lizenz und Danksagung

Apache-2.0, siehe [LICENSE](../../LICENSE). Codeg wird von [xintaofei](https://github.com/xintaofei) und den Mitwirkenden entwickelt; diese Version ergänzt es nur. Codeg baut auf [Agent Client Protocol](https://agentclientprotocol.com), [Superpowers](https://github.com/obra/superpowers), [OfficeCLI](https://github.com/iOfficeAI/OfficeCLI) und [scientific-agent-skills](https://github.com/K-Dense-AI/scientific-agent-skills) auf.
