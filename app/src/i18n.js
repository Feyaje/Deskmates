// Messages starting with "@" are keys looked up here. "@key|extra" appends extra.
// Add a language by adding an object with the same keys.
window.DeskmatesI18n = {
  en: {
    ready: "Ready when you are!",
    thinking: "Thinking…",
    tool: "Using {0}…",
    compacting: "Tidying up my memory…",
    needsYou: "I need you for a sec!",
    done: "All done!",
    subagentDone: "A helper finished.",
    failed: "Something went wrong.",
    taskDone: "Task done:",
    taskReview: "Ready for review:",
    taskMoved: "Moved:",
    taskCreated: "New task:",
    taskForYou: "Your turn:",
    bugCreated: "New bug:",
    alreadyRunning: "I'm already here!",
    pet: "Hehe!",
    wake: "Huh? I'm up!",
    hello: "Hi! I'm {0}.",
    hint: "Right-click me for characters and connections.",
    claudeOn: "Connected to Claude Code! New sessions will show up here.",
    claudeOff: "Disconnected from Claude Code.",
    codexOn: "Connected to Codex! Restart Codex to start.",
    codexOff: "Disconnected from Codex.",
    codexBusy: "Codex already has a notify program. Remove it from ~/.codex/config.toml first.",
    connectFailed: "Could not change the settings:",
    stillWaiting: "Still waiting for you!",
    love: "I love you too!",
    demo: ["Hi there!", "Hmm, let me think…", "Reading the code…", "Running commands…", "Typing… and a helper joins!", "Waiting for you…",
      "Hellooo? Still waiting!", "Oops!", "Woohoo! All done!", "*yawn*", "Zzz…", "Huh? I'm up!"],
  },
  tr: {
    ready: "Hazırım!",
    thinking: "Düşünüyorum…",
    tool: "{0} kullanıyorum…",
    compacting: "Hafızamı topluyorum…",
    needsYou: "Bir saniyeliğine sana ihtiyacım var!",
    done: "Bitti!",
    subagentDone: "Bir yardımcı işini bitirdi.",
    failed: "Bir şeyler ters gitti.",
    taskDone: "Kart tamamlandı:",
    taskReview: "İncelemeye hazır:",
    taskMoved: "Taşındı:",
    taskCreated: "Yeni kart:",
    taskForYou: "Sıra sende:",
    bugCreated: "Yeni hata:",
    alreadyRunning: "Zaten buradayım!",
    pet: "Hihi!",
    wake: "Ha? Uyandım!",
    hello: "Merhaba! Ben {0}.",
    hint: "Karakterler ve bağlantılar için bana sağ tıkla.",
    claudeOn: "Claude Code'a bağlandım! Yeni oturumlar burada görünecek.",
    claudeOff: "Claude Code bağlantısı kaldırıldı.",
    codexOn: "Codex'e bağlandım! Başlaması için Codex'i yeniden aç.",
    codexOff: "Codex bağlantısı kaldırıldı.",
    codexBusy: "Codex'te zaten başka bir notify programı var. Önce ~/.codex/config.toml dosyasından kaldır.",
    connectFailed: "Ayarlar değiştirilemedi:",
    stillWaiting: "Hâlâ seni bekliyorum!",
    love: "Ben de seni seviyorum!",
    demo: ["Selam!", "Hmm, bir düşüneyim…", "Kodu okuyorum…", "Komut çalıştırıyorum…", "Yazıyorum… bir yardımcı geldi!", "Seni bekliyorum…",
      "Hooop! Hâlâ bekliyorum!", "Eyvah!", "Yaşasın! Bitti!", "*esneme*", "Zzz…", "Ha? Uyandım!"],
  },
};

window.t = function (lang, msg, ...args) {
  if (!msg) return "";
  if (msg[0] !== "@") return msg;
  const dict = window.DeskmatesI18n[lang] || window.DeskmatesI18n.en;
  let [key, extra] = msg.slice(1).split(/\|(.*)/s);
  let arg = null;
  if (key.includes(":")) [key, arg] = key.split(/:(.*)/s);
  let text = dict[key] ?? window.DeskmatesI18n.en[key] ?? msg;
  const fill = arg !== null ? [arg, ...args] : args;
  text = String(text).replace(/\{(\d)\}/g, (_, i) => fill[i] ?? "");
  return extra ? `${text} ${extra}` : text;
};
