# Windows GitHub Actions Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Автоматически собирать unsigned Windows-инсталляторы приложения в GitHub Actions и размещать их в черновике GitHub Release.

**Architecture:** Один workflow запускается только вручную и работает на GitHub Windows runner. Он устанавливает Node.js и Rust, использует lock-файл зависимостей и передаёт управление `tauri-apps/tauri-action`, который создаёт NSIS `.exe`, WiX `.msi` и черновик релиза текущей версии.

**Tech Stack:** GitHub Actions, `windows-latest`, Node.js LTS, Rust stable, Tauri v2, `tauri-apps/tauri-action@v0`.

---

## File Map

- Create: `.github/workflows/windows-release.yml` — ручная Windows-сборка и создание черновика релиза.
- Modify: `README.md` — понятная инструкция по запуску сборки и скачиванию.
- Modify: `docs/DEVELOPMENT_NOTES.md` — решение, состав артефактов и ручные проверки.

### Task 1: Workflow автоматической Windows-сборки

**Files:**

- Create: `.github/workflows/windows-release.yml`

- [ ] **Step 1: Создать директорию workflow**

Run:

```bash
mkdir -p .github/workflows
```

Expected: папка `.github/workflows` существует.

- [ ] **Step 2: Создать workflow с ручным запуском и черновиком релиза**

Создать `.github/workflows/windows-release.yml`:

```yaml
name: Build Windows installer

on:
  workflow_dispatch:

permissions:
  contents: write

jobs:
  build-windows:
    runs-on: windows-latest
    steps:
      - name: Checkout repository
        uses: actions/checkout@v4
      - name: Setup Node.js
        uses: actions/setup-node@v4
        with:
          node-version: lts/*
          cache: npm
      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
      - name: Restore Rust build cache
        uses: swatinem/rust-cache@v2
        with:
          workspaces: ./src-tauri -> target
      - name: Install frontend dependencies
        run: npm ci
      - name: Build and create draft release
        uses: tauri-apps/tauri-action@v0
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        with:
          tagName: windows-v__VERSION__
          releaseName: Голосовая клавиатура для Windows v__VERSION__
          releaseBody: |
            Windows-версия «Голосовой клавиатуры».

            Установите файл `-setup.exe` (рекомендуется) или `.msi`.
            Установщик пока не имеет цифровой подписи, поэтому Windows может показать предупреждение SmartScreen.
          releaseDraft: true
          prerelease: true
          args: --bundles nsis,msi
```

- [ ] **Step 3: Проверить синтаксис YAML**

Проверить синтаксис YAML без изменения зависимостей:

```bash
ruby -e "require 'yaml'; YAML.load_file('.github/workflows/windows-release.yml'); puts 'workflow YAML ok'"
```

Expected: `workflow YAML ok`.

- [ ] **Step 4: Проверить, что workflow не содержит секретов приложения**

Run:

```bash
rg -n -i 'openai|api[_-]?key|certificate|password|private[_-]?key' .github/workflows/windows-release.yml
```

Expected: найдена только техническая строка `GITHUB_TOKEN`; нет ключа OpenAI, пароля или сертификата.

- [ ] **Step 5: Создать отдельный коммит workflow**

```bash
git add .github/workflows/windows-release.yml
git commit -m "ci: add Windows installer release workflow"
```

Expected: создан коммит, содержащий только workflow.

### Task 2: Инструкция для запуска и скачивания

**Files:**

- Modify: `README.md`
- Modify: `docs/DEVELOPMENT_NOTES.md`

- [ ] **Step 1: Добавить в README раздел GitHub Actions Windows-сборки**

После существующего раздела «Сборка установщика для Windows» добавить:

```md
## Получить Windows-установщик без настройки компьютера

Для сборки не нужно устанавливать Git, Rust, Node.js или IDE на Windows.

1. Откройте репозиторий на GitHub и вкладку **Actions**.
2. Выберите workflow **Build Windows installer**.
3. Нажмите **Run workflow** и подтвердите запуск.
4. Дождитесь зелёного статуса сборки.
5. Откройте вкладку **Releases**: GitHub создаст черновик Windows-релиза.
6. Откройте черновик, убедитесь, что в Assets есть файл `-setup.exe` и `.msi`, затем нажмите **Publish release**.
7. На Windows скачайте `-setup.exe` (рекомендуется), запустите его и следуйте шагам установки.

Установщик пока не имеет цифровой подписи. Поэтому Windows может показать SmartScreen-предупреждение: для личного теста выберите «Подробнее» → «Выполнить в любом случае». Не устанавливайте файл, если он скачан не со страницы Releases этого репозитория.
```

- [ ] **Step 2: Записать решение и ручную проверку в Development Notes**

В конец `docs/DEVELOPMENT_NOTES.md` добавить:

```md
## 2026-08-03 — автоматическая Windows-сборка через GitHub Actions

### Что сделано

- Добавлен ручной workflow `Build Windows installer` на GitHub Windows runner.
- Workflow создаёт черновик GitHub Release с unsigned NSIS `.exe` и WiX `.msi`.
- В Windows не требуется среда разработки: пользователь скачивает файл из опубликованного релиза.

### Что проверить после первой сборки

- GitHub Actions завершился зелёным статусом.
- В черновике релиза есть `-setup.exe` и `.msi`.
- `-setup.exe` устанавливается на Windows.
- Приложение запускается, виден значок в system tray.
- Right Ctrl начинает и останавливает запись.
- Текст после транскрибации вставляется в Notepad или остаётся в буфере обмена для ручной вставки.

### Ограничение

- Установщик не подписан: SmartScreen-предупреждение ожидаемо до покупки и настройки Windows code-signing certificate.
```

- [ ] **Step 3: Проверить текст инструкций**

Run:

```bash
rg -n 'Build Windows installer|Run workflow|-setup\\.exe|SmartScreen' README.md docs/DEVELOPMENT_NOTES.md
```

Expected: найдены инструкции и предупреждение unsigned-сборки.

- [ ] **Step 4: Создать отдельный коммит документации**

```bash
git add README.md docs/DEVELOPMENT_NOTES.md
git commit -m "docs: explain GitHub Windows installer release"
```

Expected: создан коммит только с Windows-инструкцией и заметками.

### Task 3: Локальная проверка и публикация workflow

**Files:**

- No source files changed.

- [ ] **Step 1: Проверить frontend-сборку**

Run:

```bash
npm run build
```

Expected: процесс завершён с кодом `0`.

- [ ] **Step 2: Проверить форматирование и Rust-тесты**

Run:

```bash
cd src-tauri && cargo fmt -- --check && cargo test
```

Expected: форматирование корректно, все Rust-тесты пройдены.

- [ ] **Step 3: Проверить итоговые изменения перед отправкой**

Run:

```bash
git diff origin/feature/windows-mvp...HEAD --check
git status --short
```

Expected: нет ошибок пробелов; нет случайно добавленных файлов или секретов.

- [ ] **Step 4: Отправить только новые коммиты в GitHub**

Run:

```bash
git push origin feature/windows-mvp
```

Expected: GitHub получает workflow и документацию, но не получает текущие незакоммиченные изменения интерфейса.

- [ ] **Step 5: Запустить workflow через GitHub и проверить черновик релиза**

Открыть вкладку **Actions**, выбрать **Build Windows installer**, нажать **Run workflow**. После зелёного статуса открыть **Releases** и убедиться, что черновик содержит `-setup.exe` и `.msi`.

Expected: Windows-инсталляторы доступны в черновике релиза.

## Self-Review

- Spec coverage: workflow запускается вручную, создаёт Windows-инсталляторы и черновик релиза; документация объясняет скачивание и SmartScreen; исходный код приложения не меняется.
- Placeholder scan: в плане нет `TBD`, `TODO` или неописанных шагов.
- Type consistency: имя workflow одинаково во всех задачах: `Build Windows installer`; тег релиза использует шаблон Tauri `windows-v__VERSION__`.


