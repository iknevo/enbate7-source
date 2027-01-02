//! Words and notices that several pages share, kept beside
//! [`super::TRANSLATIONS`] so the main table stays under the source cap.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Today", ["Dzisiaj", "今天", "今日", "Heute", "Hoy", "Сьогодні"]),
    ("Yesterday", ["Wczoraj", "昨天", "昨日", "Gestern", "Ayer", "Учора"]),
    ("More", ["Więcej", "更多", "その他", "Mehr", "Más", "Більше"]),
    ("Still grey? Fix it", ["Nadal szare? Napraw", "还是灰色的？修复", "まだグレーのまま？修復", "Noch grau? Beheben", "¿Sigue gris? Reparar", "Ще сіре? Виправити"]),
    ("An older Enbate7 entry can keep this off", ["Starszy wpis Enbate7 może to blokować", "旧版 Enbate7 条目可能会导致此项无法开启", "古い Enbate7 の項目が妨げになっている場合があります", "Ein älterer Enbate7-Eintrag kann dies blockieren", "Una entrada anterior de Enbate7 puede impedirlo", "Старий запис Enbate7 може блокувати це"]),
    ("3 steps", ["3 kroki", "3 个步骤", "3 ステップ", "3 Schritte", "3 pasos", "3 кроки"]),
    ("Copy text", ["Kopiuj tekst", "复制文本", "テキストをコピー", "Text kopieren", "Copiar texto", "Копіювати текст"]),
    ("Names in the window you're dictating into help Enbate7 spell them. Never saved", ["Nazwy w oknie, do którego dyktujesz, pomagają aplikacji Enbate7 je zapisać. Nigdy niezapisywane", "你正在听写的窗口中的名称能帮 Enbate7 正确拼写。绝不保存", "音声入力先のウインドウにある名前を手がかりに、Enbate7 が正しくつづります。保存はしません", "Namen im Fenster, in das du diktierst, helfen Enbate7 beim richtigen Schreiben. Nie gespeichert", "Los nombres de la ventana en la que dictas ayudan a Enbate7 a escribirlos. Nunca se guardan", "Назви у вікні, куди ви диктуєте, допомагають Enbate7 писати їх правильно. Ніколи не зберігаються"]),
    ("When you fix a name in text Enbate7 just pasted, Enbate7 adds the corrected spelling to Vocabulary", ["Gdy poprawisz nazwę w tekście, który Enbate7 właśnie wkleił, Enbate7 doda poprawną pisownię do Słownika", "当你在 Enbate7 刚粘贴的文本中改正名称时，Enbate7 会把正确的拼写加入词汇表", "Enbate7 が貼り付けたばかりのテキストで名前を直すと、Enbate7 は正しいつづりを語彙に追加します", "Wenn du einen Namen im Text korrigierst, den Enbate7 gerade eingefügt hat, fügt Enbate7 die richtige Schreibweise dem Vokabular hinzu", "Cuando corriges un nombre en el texto que Enbate7 acaba de pegar, Enbate7 añade la grafía corregida al vocabulario", "Коли ви виправляєте ім’я в тексті, який Enbate7 щойно вставив, Enbate7 додає виправлений правопис до Словника"]),
    ("Full screen · Click to record", ["Cały ekran · Kliknij, aby nagrać", "全屏 · 点按以录制", "全画面 · クリックで収録", "Ganzer Bildschirm · Klicken zum Aufzeichnen", "Pantalla completa · Haz clic para grabar", "Увесь екран · Клацніть, щоб записати"]),
    ("Show in Finder", ["Pokaż w Finderze", "在访达中显示", "Finder に表示", "Im Finder zeigen", "Mostrar en Finder", "Показати у Finder"]),
    ("Move to Trash", ["Przenieś do kosza", "移到废纸篓", "ゴミ箱に入れる", "In den Papierkorb legen", "Trasladar a la papelera", "Перемістити в смітник"]),
    ("Annotation", ["Adnotacja", "标注", "注釈", "Anmerkung", "Anotación", "Анотація"]),
    ("Video expired", ["Wideo wygasło", "视频已过期", "動画の期限切れ", "Video abgelaufen", "El vídeo caducó", "Відео застаріло"]),
    ("Release notes", ["Informacje o wydaniu", "发行说明", "リリースノート", "Versionshinweise", "Notas de la versión", "Примітки до випуску"]),
    ("{} dictations selected", ["Zaznaczone dyktowania: {}", "已选择 {} 个听写", "{} 件の音声入力を選択中", "{} Diktate ausgewählt", "{} dictados seleccionados", "Вибрано диктувань: {}"]),
    ("Copy puts the selected dictations on the clipboard, oldest first, with a blank line between each", ["Kopiowanie umieszcza zaznaczone dyktowania w schowku, od najstarszego, z pustą linią między każdym", "复制会把选中的听写放到剪贴板，最旧的在前，每条之间空一行", "コピーすると選択した音声入力が古い順にクリップボードへ入り、それぞれの間に空行が入ります", "Kopieren legt die ausgewählten Diktate in die Zwischenablage, das älteste zuerst, mit einer Leerzeile dazwischen", "Copiar pone los dictados seleccionados en el portapapeles, del más antiguo al más reciente, con una línea en blanco entre cada uno", "Копіювання кладе вибрані диктування в буфер обміну, від найстарішого, з порожнім рядком між ними"]),
    ("Delete {} dictations", ["Usuń dyktowania: {}", "删除 {} 个听写", "{} 件の音声入力を削除", "{} Diktate löschen", "Eliminar {} dictados", "Видалити диктування: {}"]),
    ("Clean up what I say", ["Porządkuj to, co mówię", "整理我说的话", "話した内容を整える", "Gesprochenes bereinigen", "Limpiar lo que digo", "Очищати сказане"]),
    ("Words on screen", ["Słowa na ekranie", "屏幕上的词", "画面上の言葉", "Wörter auf dem Bildschirm", "Palabras en pantalla", "Слова на екрані"]),
    ("Learn from corrections", ["Ucz się z poprawek", "从修改中学习", "修正から学習", "Aus Korrekturen lernen", "Aprender de las correcciones", "Навчання на виправленнях"]),
    ("Show in folder", ["Pokaż w folderze", "在文件夹中显示", "フォルダーに表示", "Im Ordner zeigen", "Mostrar en la carpeta", "Показати в теці"]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("3 steps", "3 étapes"),
    ("Windows wants your OK in Startup Apps first.", "Windows veut d'abord votre accord dans Applications au démarrage."),
    ("Copy text", "Copier le texte"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("3 steps", "3 etapas"),
    ("Windows wants your OK in Startup Apps first.", "O Windows quer seu OK primeiro em Aplicativos de inicialização."),
    ("Copy text", "Copiar texto"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("3 steps", "3 шага"),
    ("Windows wants your OK in Startup Apps first.", "Windows сначала хочет вашего согласия в Приложениях автозагрузки."),
    ("Copy text", "Скопировать текст"),
];

#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("3 steps", "3 lépés"),
    ("Windows wants your OK in Startup Apps first.", "A Windows előbb az Ön jóváhagyását kéri az Indítópult alkalmazásoknál."),
    ("Copy text", "Szöveg másolása"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("3 steps", "3 adım"),
    ("Windows wants your OK in Startup Apps first.", "Windows önce Başlangıç Uygulamaları'nda onayınızı istiyor."),
    ("Copy text", "Metni kopyala"),
];
