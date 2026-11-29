# Deskmates

Masaüstünde yaşayan küçük bir piksel maskot. AI ajanlarının ve projelerinin ne
yaptığını gösterir: düşünüyor, çalışıyor, seni bekliyor, bitti ya da hata var.

![Deskmates karakterleri](docs/deskmates.gif)

Altı temel durumun (boşta, çalışıyor, mutlu, bekliyor, hata, uyuyor) yanında
on iki ek animasyonu var: ajanın kullandığı araca göre kitap okur ya da
terminale bakar, büyük işlerde konfetiyle kutlar, el sallar, sürüklenirken
sallanır, görev çubuğunda oturur, gözleriyle imleci izler, uyumadan önce
esner, uzun süre bekletilince ısrarla çağırır, alt ajanlar için mini bir
yardımcı çıkarır ve sevilince kalpler saçar. Görev çubuğunda otururken
çoğu animasyonu oturarak oynar. Her karakterin hafif sola ve sağa dönük
sürümü de var (sağ tık → Yön).

## Kurulum

[Releases](../../releases) sayfasından sistemine uygun kurulum dosyasını indirip
çalıştır. Maskot sağ alt köşede belirir. Ayarlar için maskota sağ tıkla.
İlk açılışta sistemle birlikte başlama açılır, menüden kapatabilirsin.

| İşlem | Nasıl |
|---|---|
| Menü (karakter, boyut, dil, bağlantılar) | Maskota ya da tepsi simgesine sağ tıkla |
| Taşı | Sürükle |
| Sev | Tıkla |
| Sonraki karakter | Çift tıkla |

## Claude Code ve Codex'e bağla

Maskota sağ tıkla → **Bağlantılar** → **Claude Code'a bağlı** ve/veya
**Codex'e bağlı**. Deskmates ayar dosyasını kendisi düzenler, asıl dosyanın
bir kopyasını yanında tutar (`*.deskmates-backup`). Kaldırmak için yeniden tıkla.

- **Claude Code** (`~/.claude/settings.json`): Claude çalışırken çalışır, izin
  isterken seni bekler, bitince sevinir. Yeni oturumlarda devreye girer.
- **Codex** (`~/.codex/config.toml`): her tur bitince sevinir, son mesajı
  gösterir. Bağladıktan sonra Codex'i yeniden aç. Codex'te zaten başka bir
  `notify` programı varsa Deskmates ona dokunmaz.

## Tepki verdir

```bash
curl "http://127.0.0.1:47321/event?state=happy&message=Yayin%20bitti"
deskmate say "Derleme bitti" --state happy
```

Mudget Studio için: `integrations/mudget/README.md`.

## Kendi karakterin

Sağ tık → *Karakter klasörümü aç* klasörüne `character.json` + `sheet.png`
içeren bir klasör bırak. Biçim için [CONTRIBUTING.md](CONTRIBUTING.md).

Lisans: kod MIT, karakter çizimleri CC0. Anthropic ya da OpenAI ile bağı yoktur.
