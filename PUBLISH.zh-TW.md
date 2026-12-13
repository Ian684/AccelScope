# 將 AccelScope 放到 GitHub

使用 AccelScope-source.zip。解壓縮後，在含有 Cargo.toml 和 .github 的 AccelScope 資料夾中開啟 PowerShell。請保留 .github、.gitignore 和 reference，後者包含範例驗證資料。

1. 在 [GitHub 建立儲存庫](https://github.com/new)，擁有者選 Ian684，名稱填 AccelScope，自行選擇可見度。讓儲存庫保持空白，略過 README、.gitignore 和授權條款。
2. 在本機執行下列指令。檢查 git status 的清單，確認沒有個人檔案或執行檔。

```powershell
git init -b main
git add .
git status --short
git commit -m "Initial release of AccelScope 0.3.0"
git remote add origin https://github.com/Ian684/AccelScope.git
git push -u origin main
```

3. 查看 GitHub 的 Actions 分頁，確認 Windows 與 Linux 測試結果。若遠端已經有提交，先確認遠端內容，避免強制推送。
4. 若要分享免編譯版本，在 Releases 建立 v0.3.0 標籤，選擇 main，附上 AccelScope-Windows-x64.zip。若同時發布 SHA256 清單，請一起附上清單所列的原始檔案，GitHub 自動產生的原始碼封裝會有不同雜湊值。

[GitHub 官方操作說明](https://docs.github.com/en/migrations/importing-source-code/using-the-command-line-to-import-source-code/adding-locally-hosted-code-to-github)
