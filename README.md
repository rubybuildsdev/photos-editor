# photos-editor

Editor foto desktop ringan yang ditulis dengan Rust dan egui, dibuat mengikuti tampilan gelap dan alur kerja crop milik Windows Photos. Target utamanya adalah Arch Linux dengan Hyprland (Wayland), dan tetap bisa di-build untuk Windows maupun macOS.

## Screenshot

Membuka file SVG (dirender ke 1024x768):

![Membuka SVG](docs/screenshots/svg.png)

Membuka file HEIC (900x1600):

![Membuka HEIC](docs/screenshots/heic.png)

Membuka file RAW kamera Canon (3088x2056):

![Membuka RAW](docs/screenshots/raw.png)

## Fitur

- Membuka gambar lewat tombol Buka, paste dari clipboard (`Ctrl+V`), atau drag and drop file langsung ke jendela.
- Format yang bisa dibuka: PNG, JPG, JPEG, SVG, WebP, BMP, GIF, HEIF/HEIC, AVIF, dan RAW kamera (DNG, CR2, CR3, NEF, ARW, RAF, ORF, RW2, dan sejenisnya). SVG dirender dengan resvg, HEIF/HEIC didecode dengan libheif, dan RAW dikembangkan dengan LibRaw.
- Crop dengan 15 pilihan rasio aspek di panel kanan: bebas, asli, persegi, 9:16, 16:9, 4:5, 5:4, 3:4, 4:3, 2:3, 3:2, 7:5, 5:7, 21:9, dan 9:21.
- Kotak crop bisa digeser dan diubah ukurannya lewat keempat sudut dengan rasio terkunci kecuali pada mode bebas.
- Coret sederhana dengan pilihan pensil bebas, garis, panah, dan kotak, lengkap dengan pilihan warna dan ketebalan garis.
- Menyalin hasil edit ke clipboard (`Ctrl+C` atau tombol Salin) dan menyimpan ke format PNG atau JPG.
- Undo hingga 64 langkah terakhir lewat `Ctrl+Z` atau tombol Undo.

## Pintasan papan ketik

| Pintasan | Fungsi |
| --- | --- |
| `Ctrl+V` | Tempel gambar dari clipboard |
| `Ctrl+C` | Salin hasil edit ke clipboard |
| `Ctrl+Z` | Batalkan perubahan terakhir |

## Kebutuhan sistem

Di Linux (khususnya Arch Linux + Hyprland Wayland), pastikan paket berikut terpasang agar dialog file dan clipboard berjalan lancar:

```bash
sudo pacman -S rust wl-clipboard xdg-desktop-portal xdg-desktop-portal-hyprland libheif
```

Clipboard memakai `arboard` dengan fitur `wayland-data-control`, ditambah dukungan `wl-paste` dan `wl-copy` saat sesi Wayland aktif agar hasil salinan tetap bertahan di clipboard. Di Windows dan macOS, Cargo otomatis memakai backend bawaan OS tanpa dependensi Wayland.

## Cara build dan jalankan

```bash
git clone https://github.com/rubybuildsdev/photos-editor.git
cd photos-editor
cargo build --release
cargo run --release
```

Untuk menjalankan mode pengembangan tanpa optimasi release:

```bash
cargo run
```

## Variabel lingkungan

Salin `.env.example` menjadi `.env` jika ingin mengatur variabel bawaan seperti level log Rust atau backend jendela Linux. File `.env` sudah masuk ke `.gitignore` agar pengaturan lokal tidak ikut terunggah ke repositori.

## Lisensi

Proyek ini dirilis di bawah lisensi MIT. Lihat berkas [LICENSE](LICENSE) untuk detail lengkapnya.
