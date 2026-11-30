# راهنمای تحویل و انتشار فورک Hex با مدل‌های API

این بسته برای شخصی است که قرار است سورس را در یک **فورک واقعی GitHub** منتشر کند.
خود برنامه یک اپلیکیشن دسکتاپ Rust است؛ انتشار سورس در GitHub به سرور یا deploy وب نیاز ندارد.
ساخت فایل نصب و انتشار Release مرحله‌ای جداست. این بسته چیزی را در GitHub منتشر نکرده است.

> **به‌روزرسانی:** سورس در مخزن عمومی `https://github.com/eb30u/hex` منتشر شده است.
> Releaseهای `v0.1.0-api-stt` و `v0.1.1-api-stt` باینری ویندوز را به‌صورت asset دارند
> (فایل اجرایی هرگز داخل git commit نمی‌شود). بخش ۶ تغییرات v0.1.1 را توضیح می‌دهد.

## ۱. محتویات بسته

- `source/`: سورس کامل آمادهٔ بررسی، شامل فایل‌های مخفی موردنیاز، منابع، تست‌ها و مجوزها.
- `windows/hex.exe` و `windows/hex.com`: باینری اجرایی x64 دارای قابلیت API همراه با `README_FA.md` و `Start Hex.cmd`.
- `changes.patch`: تفاوت‌های همین سورس با commit پایهٔ مشخص پروژهٔ اصلی.
- `PACKAGE.json`: commit پایه، فهرست تغییرات و اطلاعات ساخت بسته.
- `SHA256SUMS`: هش تمام فایل‌های بسته به‌جز خود فهرست هش.
- `tools/import-fork-handoff.py`: ابزار بررسی بسته و انتقال patch به کلون تمیز.
- `previews/`: در صورت وجود، تصاویر آزمایشی رابط بومی در حالت روشن و تیره؛ این‌ها golden لینوکس نیستند.

مدل‌های دانلودشده، `target`، کلیدهای واقعی API، تنظیمات شخصی، تاریخچهٔ گفتار
و پوشهٔ `.git` در بسته قرار نمیگیرند. باینری ویندوز همان نسخهای است که مصرفکننده میتواند مستقیماً اجرا کند. برای حفظ تاریخچه، **سورس را با `git init` به مخزن مستقلی تبدیل نکنید**؛
از روش patch روی فورک استفاده کنید. فیکسچرهای متنی داخل `tests/fixtures` بخشی از تست‌های پروژه هستند.
کش عمومی حساب Cloudflare که در upstream هم tracked بوده، از سورس ZIP کنار گذاشته شده است؛
patch آن فایل موروثی را تغییر نمی‌دهد. فهرست این استثنا در `PACKAGE.json` ثبت شده است.

پایهٔ این تحویل:

```text
https://github.com/anomalyco/hex
branch: dev
commit: b6cddafaca648a8bcba354b7e4fb4f50756336b7
```

هش فایل‌های بدون تغییر با tree همین commit مقایسه شده است. patch شامل تغییرات workflow،
امضای انتشار یا به‌روزرسان نیست. اگر upstream بعداً جلو رفت، ابتدا patch را روی همین پایه وارد کنید؛
سپس تغییرات جدید upstream را جداگانه merge و بررسی کنید.

## ۲. قابلیت اضافه‌شده

- مدل‌های دلخواه با پروتکل Gemini `generateContent` و سرویس‌های سازگار با OpenAI `/audio/transcriptions`.
- تا ۱۰۰ مدل ذخیره‌شده و برای هر مدل ۱ تا ۱۰۰ کلید یکتا.
- انتخاب چرخشی کلیدها بین درخواست‌ها؛ وضعیت چرخش در طول اجرای برنامه حفظ می‌شود.
- کنار گذاشتن موقت کلیدهای ردشده، محدودشده و دچار خطای موقت؛ حداکثر ۳ تلاش با کلیدهای متفاوت.
- سقف ۱۲۰ ثانیه برای درخواست و ۴۰ ثانیه برای هر تلاش؛ صوت حداکثر پنج دقیقه.
- رابط بومی Rune با تم روشن/تیره، ویرایش، حذف با تأیید، ورودی پوشیده و افزودن گروهی کلیدها.
- هماهنگی تنظیمات با CLI، اعتبارسنجی و حذف کلیدها از خروجی خواندنی CLI.

قابلیت در کد **به‌صورت پیش‌فرض خاموش** است:

1. `Labs > Models > API speech models` را روشن کنید.
2. در `General > API speech models` گزینهٔ `Add API model…` را بزنید.
3. provider، نام نمایشی، شناسهٔ مدل فعال دارای ورودی صوت، آدرس پایه، زبان اختیاری و کلیدها را وارد کنید.
4. `Save model` و سپس `Use` را بزنید. ذخیره به‌تنهایی مدل را انتخاب نمی‌کند.

آدرس پایهٔ Gemini: `https://generativelanguage.googleapis.com/v1beta`.
آدرس پایهٔ OpenAI: `https://api.openai.com/v1`. برای سرویس سازگار، base URL همان سرویس را وارد کنید.
پسوند endpoint را برنامه اضافه می‌کند. `fa` راهنمای زبان فارسی است؛ خالی یعنی تشخیص خودکار.
نام‌های قدیمی مثل Gemini 1.5 را بدون بررسی موجود بودن در سرویس به‌عنوان preset فعال معرفی نکنید.

فقط dictation کاربر در صورت انتخاب مدل API به همان سرویس فرستاده می‌شود. Meetings، پردازش‌های
پس‌زمینه و API تبدیل گفتار محلی مسیر محلی خود را دارند. خطای cloud موجب ارسال به provider دیگری نمی‌شود.
کلیدها فعلاً در `settings.json` بدون رمزگذاری ذخیره می‌شوند؛ ورودی پوشیده به معنی رمزگذاری روی دیسک نیست.
کلیدهای Gemini متعلق به یک پروژه سهمیهٔ مشترک دارند و چرخش، سهمیه را افزایش نمی‌دهد.
جزئیات: `source/docs/features/own-models.md` و `source/docs/plans/cloud-stt-progress.md`.

## ۳. ساخت فورک و انتقال تغییرات

پیش‌نیاز: Git، Python 3.10 یا جدیدتر، و دسترسی به حساب GitHub مقصد. فرمان‌ها در PowerShell نوشته شده‌اند.
مسیرهای نمونه و `YOUR_ACCOUNT` را جایگزین کنید. فایل ZIP را ابتدا استخراج کنید.

1. در صفحهٔ `https://github.com/anomalyco/hex` دکمهٔ **Fork** را بزنید و حساب مقصد را انتخاب کنید.
   شاخهٔ `dev` باید در فورک موجود باشد. GitHub باید مخزن را به‌عنوان fork از پروژهٔ اصلی نمایش دهد.
2. فعلاً GitHub Actions فورک را فعال نکنید. workflowهای اصلی به زیرساخت و مجوزهای انتشار Anomaly
   وابسته‌اند؛ وجود آن‌ها به معنی آماده بودن انتشار این فورک نیست.
3. در PowerShell:

```powershell
git clone --config core.autocrlf=false https://github.com/YOUR_ACCOUNT/hex.git hex-api-fork
Set-Location hex-api-fork
git remote add upstream https://github.com/anomalyco/hex.git
git fetch upstream dev
git switch -c feat/cloud-stt b6cddafaca648a8bcba354b7e4fb4f50756336b7

$handoff = 'C:\handoff\hex-api-stt-handoff'
python "$handoff\tools\import-fork-handoff.py" --package "$handoff" --repository .
```

فرمان آخر فقط فایل‌ها، checksum، تمیز بودن کلون، commit پایه و قابلیت اعمال patch را بررسی می‌کند.
گزینهٔ `core.autocrlf=false` در فرمان clone پایان خط‌ها را برای تطبیق دقیق checksum در ویندوز ثابت نگه می‌دارد.
بعد از موفقیت، برای انتقال واقعی:

```powershell
python "$handoff\tools\import-fork-handoff.py" --package "$handoff" --repository . --apply
git diff --check
git diff --stat
git status --short
```

ابزار هیچ remote، شاخه یا commit را تغییر نمی‌دهد؛ commit/push هم انجام نمی‌دهد.
اگر خطا داد، علت را رفع کنید؛ از `--reject`، force push یا پاک کردن تغییرات موجود برای دور زدن خطا استفاده نکنید.
بعد از بررسی تغییرات، آن‌ها را موقتاً stage کنید تا `scripts/check` فایل‌های تازه را هم در `git ls-files` ببیند:

```powershell
git add --all
```

راه جایگزین بدون Python، پس از بررسی دستی `SHA256SUMS` و قرار گرفتن روی همان commit تمیز:

```powershell
git apply --check "$handoff\changes.patch"
git apply "$handoff\changes.patch"
git add --all
```

سورس داخل `source/` برای مطالعه و بازیابی است. کپی کامل آن روی آخرین `dev` ممکن است تغییرات جدید upstream
را عقب ببرد؛ برای انتقال، patch و پایهٔ مشخص‌شده را ترجیح دهید.

## ۴. بررسی و ساخت

فایل `AGENTS.md`، `docs/windows.md` و `docs/design-system.md` را بخوانید. وابستگی‌های native و
دسترسی شبکه برای دانلود crateها و وابستگی‌های pin‌شده لازم است. نسخه‌های `Cargo.lock` و pinهای Rune را نگه دارید.

### ویندوز x64

Rust stable MSVC، Visual Studio C++ Build Tools، CMake و برای backend گرافیکی Vulkan SDK لازم‌اند.
قبل از اجرای `scripts/setup-windows.ps1` محتوای آن را بررسی کنید؛ ممکن است پیش‌نیازها را نصب کند.

```powershell
$env:HEX_LOCAL_BUILD = '1'
cargo fmt --all --check
cargo clippy --locked --bin hex -- -D warnings
cargo build --locked --bin hex
Start-Process -FilePath '.\target\debug\hex.exe' -ArgumentList 'app'
```

`HEX_LOCAL_BUILD=1` را **هنگام build** تنظیم کنید تا نسخهٔ سفارشی از feed رسمی Anomaly خودکار جایگزین نشود.
وقتی Vulkan SDK ندارید، قبل از فرمان‌های Cargo از این override مخصوص همان ترمینال استفاده کنید:

```powershell
$env:TRANSCRIBE_CMAKE_ARGS = '-DTRANSCRIBE_VULKAN=OFF'
```

این حالت برای مدل‌های محلی از CPU استفاده می‌کند و برای API به GPU محلی نیاز ندارد.
برای build قابل‌انتقال به دستگاه‌های دیگر، مستندات CPU baseline را رعایت کنید و
`-DGGML_NATIVE=OFF` را نیز به `TRANSCRIBE_CMAKE_ARGS` اضافه کنید. بیلد این بسته قبلاً فقط روی دستگاه سازنده اجرا شده است.
برای ساخت release محلی از `cargo build --release --locked --bin hex` با همین متغیرهای محیطی مناسب استفاده کنید.
منشأ و وضعیت امضای فایل را در Release توضیح بدهید؛ فایل unsigned را signed معرفی نکنید.

### تست‌های هدفمند

از `scripts/check` استفاده کنید تا تنظیمات timeout و جداسازی تست‌ها اعمال شود؛ `cargo-nextest` را نصب داشته باشید.
این فرمان‌ها برای Bash هستند. در ویندوز، Git Bash لازم است و `python3` باید در همان محیط موجود باشد.
در PowerShell، Bash را به‌صراحت فراخوانی کنید؛ فرمان‌های Bash پایین را در PowerShell مستقیم اجرا نکنید.

```bash
scripts/check labs control::settings
scripts/check transcription::cloud transcription::engine app_settings:: rune_ui:: desktop::i18n durable::
HEX_UPDATE_LABS_JSON=1 scripts/check labs::web
```

در ویندوز بدون SDK، متغیر `TRANSCRIBE_CMAKE_ARGS` را در محیطی که Bash را اجرا می‌کند هم تنظیم کنید.
اجرای `scripts/check` روی `source/` بدون `.git` برای شمارش فایل‌های tracked شکست می‌خورد؛ تست‌ها را پس از انتقال
به کلون واقعی و stage کردن فایل‌های جدید اجرا کنید.

### تصاویر مرجع لینوکس و موارد باقی‌مانده

در محیط لینوکس با وابستگی‌های native، مطابق `AGENTS.md` تصاویر مرجع را بازسازی و تک‌تک بررسی کنید:

```bash
HEX_UPDATE_GOLDENS=1 cargo test --locked --bin hex rune_ui
scripts/check rune_ui
```

این فرمان خاص به‌روزرسانی golden است؛ برای سایر تست‌ها همان `scripts/check` را به کار ببرید.
تصاویر جدید یا تغییرکردهٔ `tests/golden/` را همراه تغییرات UI commit کنید.
اگر GPU موجود نیست، مسیر lavapipe در `docs/design-system.md` توضیح داده شده است.

در این تحویل، ۹۳۴ تست مرتبط متمایز در دو اجرای isolated نهایتاً پاس شده‌اند؛
این عدد به معنی پاس شدن کل تست‌های تمام سیستم‌عامل‌ها نیست. قالب‌بندی، Clippy باینری،
تست pinها، رابط آزمایشی روشن/تیرهٔ ویندوز و ذخیره/بازیابی پروفایل ۱۰۰کلیدی بررسی شده‌اند.
دو تست قدیمی وابسته به locale اصلاح شده‌اند، بدون تغییر رفتار زبان در محصول.
بازسازی goldenهای لینوکس و آزمایش واقعی provider با کلید معتبر هنوز انجام نشده‌اند.

تست دستی نفر تحویل‌گیرنده: با حساب و کلید خودش افزودن/ویرایش/حذف مدل، صدای فارسی،
چرخش بین چند کلید معتبر، پاسخ به کلید نامعتبر و rate limit، برگشت به مدل محلی و
خاموش کردن Labs را بررسی کند. هیچ کلید یا ضبط واقعی را commit نکند.
می‌توان برای تست‌های رفتاری از کلیدهای آزمایشی استفاده کرد؛ این جایگزین تأیید پذیرش واقعی provider نیست.

## ۵. commit و انتشار در فورک خودتان

بعد از انتقال، بررسی، رفع تعارض‌های احتمالی با upstream و اجرای تست‌ها:

```powershell
git add --all
git diff --cached --check
git diff --cached --stat
git commit -m 'feat: add opt-in API speech models with rotating keys'
git push -u origin feat/cloud-stt
```

در GitHub یک PR **داخل فورک خودتان** از `feat/cloud-stt` به `dev` همان فورک باز کنید؛ base repository را کنترل کنید.
برای دریافت تغییرات جدید upstream، پس از commit محلی می‌توانید `git fetch upstream dev` و سپس
`git merge upstream/dev` را در شاخهٔ feature انجام دهید؛ تعارض‌ها را دستی رفع و بررسی‌ها را دوباره اجرا کنید.

در توضیح PR: دو provider، خاموش بودن پیش‌فرض، ۱۰۰ کلید، سیاست retry/cooldown،
ارسال صدا، ذخیرهٔ بدون رمزگذاری، وضعیت تست‌ها و بررسی‌های باقی‌مانده را ذکر کنید.
`CONTRIBUTING.md` فعلی upstream می‌گوید PR خارجی قبول نمی‌کنند؛ اگر خواستید upstream را مطلع کنید،
پس از تصمیم مالک فورک از مسیر Issue معرفی کنید، نه با فرض پذیرش PR.

بعد از merge در فورک، اگر مایل بودید default branch همان فورک را روی `dev` بگذارید.
وب‌سایت Cloudflare، releaseهای امضاشده، credentialها و CI انتشار upstream خودبه‌خود به فورک منتقل نمی‌شوند.
تا زمانی که زیرساخت اختصاصی و بررسی‌شده ندارید، build را محلی با `HEX_LOCAL_BUILD=1` انجام دهید
و workflowهای release/deploy/signing را فعال نکنید. انتشار سورس به اجرای این workflowها نیاز ندارد.

برای ساخت installer ویندوز به `scripts/build-windows-installer.ps1`، `packaging/windows/hex.iss`
و `docs/windows-signing.md` مراجعه کنید؛ این کار به release build، ابزار Inno Setup و در صورت نیاز
گواهی امضای ناشر فورک نیاز دارد. از اعتبارنامه یا نام ناشر رسمی Anomaly به‌عنوان اعتبارنامهٔ فورک استفاده نکنید.

## ۶. مجوز و بازسازی بسته

پروژه MIT است. `LICENSE` با متن copyright اصلی و `THIRD_PARTY_NOTICES.md` را حفظ کنید.
README فورک را صریحاً غیررسمی معرفی می‌کند؛ لینک‌های دانلود موجود در بخش upstream، نسخهٔ دارای API این فورک نیستند.

برای تولید دوبارهٔ یک بستهٔ تحویل از سورس تغییرکرده، با Python و Git نصب‌شده:

```powershell
python scripts/prepare-fork-handoff.py --output '..\hex-api-stt-handoff-new.zip'
```

این ابزار فقط فایل‌های شناخته‌شدهٔ upstream و فایل‌های افزودهٔ اعلام‌شده را بسته‌بندی می‌کند،
patch را به‌صورت محلی اعمال و نتیجه را مقایسه می‌کند و فایل checksum می‌سازد.
برای دریافت tree و محتوای فایل‌های پایه به GitHub دسترسی خواندنی دارد؛ چیزی push نمی‌کند.
اگر فایل جدیدی برای feature اضافه کردید، ابتدا فهرست `ADDITIONS` داخل اسکریپت را به‌روز کنید.
تست‌های آفلاین ابزار انتقال و بسته‌بندی با `python scripts/test-fork-handoff.py` اجرا می‌شوند.

فایل `PACKAGE.json` مرجع تعداد فایل‌ها، patch و commit پایه است. SHA-256 کنار ZIP برای کنترل انتقال است؛
checksum به‌تنهایی امضای دیجیتال ناشر نیست.

## ۶. v0.1.1: آزادسازی مدل محلی هنگام انتخاب API

در `v0.1.0-api-stt` اگر در همان اجرای Hex یک مدل محلی لود می‌شد (تغییر زبان، تعویض مدل
یا تغییر دستگاه) و بعد مدل API با **Use** انتخاب می‌شد، وزن‌های Whisper تا پایان عمر
برنامه در RAM می‌ماندند؛ روی دستگاه آزمایش حدود ۸۴۵ مگابایت. پارک‌کردن مدل فقط هنگام
استارت بررسی می‌شد و انتخاب API فقط مسیر stream/pause را عوض می‌کرد، نه حافظه را.

`v0.1.1-api-stt` این مسیرها را اصلاح می‌کند:

- `Command::Unload` در موتور تبدیل گفتار: مدل لودشده را همان لحظه پارک و حافظه را آزاد
  می‌کند و انتخاب مدل را برای لود بعدی نگه می‌دارد (`src/transcription/engine.rs`).
- `ModelSwap::cancel`: لود در جریان یا مدل آمادهٔ تعویض را لغو می‌کند تا حافظهٔ اضافی
  رها شود (`src/transcription/local_transcriber.rs`).
- حلقهٔ شنوندهٔ ویندوز هنگام تغییر تنظیمات، با `api_dictation()` بررسی می‌کند که دیکته
  به API می‌رود؛ در این حالت `want()`/`start_reload()`/`take_ready()` اجرا نمی‌شوند و با
  گذار به API، مدل پارک می‌شود (`src/windows/dictation.rs`).

نتیجهٔ اندازه‌گیری روی Windows 11 (i7-14650HX): پس از لود کامل مدل محلی Working Set حدود
۹۳۵ مگابایت بود؛ با روشن‌کردن دوبارهٔ Labs و انتخاب‌شده‌بودن مدل API، بدون ری‌استارت به
حدود ۷۴ مگابایت رسید و لاگ `unloaded the speech model reason="api dictation"` ثبت شد.
از استارت با API انتخاب‌شده هم مدل اصلاً لود نمی‌شود. بازگشت به مدل محلی، مدل را در
دیکتهٔ بعدی به‌صورت خودکار لود می‌کند. تغییر رفتار در `docs/features/own-models.md` هم ثبت شده است.
