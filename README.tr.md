# Deskmates

Masaüstünde yaşayan küçük bir piksel maskot. AI ajanlarının ve projelerinin ne
yaptığını gösterir: düşünüyor, çalışıyor, seni bekliyor, bitti ya da hata var.

![Deskmates karakterleri](docs/deskmates.gif)

## Kurulum

[Releases](../../releases) sayfasından sistemine uygun kurulum dosyasını indirip
çalıştır. Maskot sağ alt köşede belirir. Ayarlar için tepsi simgesine sağ tıkla.
İlk açılışta sistemle birlikte başlama açılır, tepsiden kapatabilirsin.

| İşlem | Nasıl |
|---|---|
| Taşı | Sürükle |
| Sev | Tıkla |
| Karakter değiştir | Çift tıkla ya da tepsi → Next character |
| Boyut, dil, otomatik başlatma | Tepsi menüsü |

## Tepki verdir

```bash
curl "http://127.0.0.1:47321/event?state=happy&message=Yayin%20bitti"
deskmate say "Derleme bitti" --state happy
```

- **Claude Code:** `integrations/claude-code/settings.json` içeriğini `~/.claude/settings.json` dosyasına ekle.
- **Codex:** `integrations/codex/config.toml` içindeki sistemine uygun `notify` satırını `~/.codex/config.toml` dosyasına ekle.
- **Mudget Studio:** `integrations/mudget/README.md`.

## Kendi karakterin

Tepsi → *Open my characters folder* klasörüne `character.json` + `sheet.png`
içeren bir klasör bırak. Biçim için [CONTRIBUTING.md](CONTRIBUTING.md).

Lisans: kod MIT, karakter çizimleri CC0. Anthropic ya da OpenAI ile bağı yoktur.
