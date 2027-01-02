# AccelScope 使用手冊

## 0.3 串流核心與架構探索

解壓縮後直接開啟 reference/index.html，就能操作完整結果，不用安裝任何工具。選擇「僅顯示達標時脈」可以篩出符合 150 MHz 目標的設計。調整 LUT4 和每個緩衝區的記憶體分區上限，點選散點或表格，再展開最下方的 SystemVerilog 區塊下載該設計。

這次以 blend_u32 的 32 位元無號運算為例。12 種架構完成 Yosys 合成和 nextpnr 佈局繞線，只有 x1_split16 在測試外殼內達到目標。比較 30 組排程後，最快方案仍比這台電腦的 CPU 慢。這個判斷有助於在投入板卡整合前排除不適合的工作負載。

開啟 `reference/replay.html` 可以逐拍查看各架構前 128 個週期。預設的八通道範例在第 12 拍遇到下游暫停。按下一拍，觀察輸出 ID 5 和通道 0 的資料保持不變。跳到第 26 拍則能看到重設。12 組模擬共 49,152 個週期，接受 31,698 拍，送出 31,173 拍，另有 525 拍因重設清除。

### 重新執行硬體探索

Windows 版需 64 位元 Python 3.10 以上和 Node.js 22 以上。第一次 npm ci 會下載鎖定版本的工具，之後可離線運作。在解壓資料夾內使用 PowerShell，輸出目錄須為新名稱。

```powershell
npm ci --ignore-scripts
.\accelscope.exe explore examples\stream.c examples\stream.json blend_u32:3 build\search
Start-Process .\build\search\index.html
```

若已安裝 GCC，可執行 `node tools/check-flow.mjs build/search`，用隨附的 C 函式驗證各組 RTL。此指令只適用於原始 blend_u32 範例。若希望重測自己的 CPU，請執行 `python tools/calibrate.py | Set-Content -Encoding utf8 local.json` 並將探索指令中的設定檔換成 local.json。

若安裝了 GCC 和支援 C++17 的 G++，可以在完成範例探索後重跑串流模擬，產生新的波形頁面。

```powershell
python -m pip install yowasp-yosys==0.71.0.0.post1285
node tools/check-stream.mjs build/search
Start-Process .\build\search\replay.html
```

### 套用自己的程式

先用 scan 查看 rtl 欄位，只有非 null 的迴圈支援自動產生硬體。用 init 建立新設定，填入時脈、頻寬、啟動延遲與實測的 cpu_ns。將 explore 的三個輸入依次換成程式檔、設定檔和迴圈識別碼。探索時，通道數、II 與深度由搜尋器決定。

目前限一個 void 函式內只有一個從零開始的 for 迴圈、兩個 32 位元無號輸入指標、一個同型別輸出指標與整數長度。三個緩衝區須互不重疊。迴圈只接受直接索引的單行賦值，運算支援加、減、位元 AND、OR、XOR 和帶 u 後綴的無號常數。更複雜的程式仍可用 analyze 進行初篩。

啟動時讓 rst 維持高電位至少一個上升緣。只有 valid 和 ready 同時為高時才傳輸。keep 的每個位元標示一條有效通道，in_last 標示最後一拍。下游暫停接收有效輸出時整條管線會保持原值，重設則會清除尚未送出的資料。測試外殼用串列輸入和簽章暫存器評估時脈。記憶體分區和資料搬移採模型估算，實際板卡仍需控制器、腳位設定、介面和量測。詳見 [EXPLORER.md](EXPLORER.md)。

## 先看範例

Windows x64 版請完整解壓。在資料夾內開啟 PowerShell 執行下列指令。內建範例不需要 Python。

```powershell
.\accelscope.exe demo demo-report
Start-Process .\demo-report\index.html
```

選取 mix_u32，切換「往返傳輸」、「4 倍頻寬」、「資料常駐」。右上角可以切換迭代次數。加速比大於 1 表示在這組假設下可能有利。輸出資料夾須使用新名稱。

## 分析自己的程式

Windows 套件附 libclang，另需安裝 64 位元 Python 3.10 以上版本，並讓 python 指令可用。原始碼版請參照 README.md 安裝依賴。分析只讀取你信任的程式與標頭，不執行使用者程式。

```powershell
.\accelscope.exe scan examples\kernels.c
.\accelscope.exe init examples\kernels.c my-design.json
notepad my-design.json
.\accelscope.exe analyze examples\kernels.c my-design.json my-report
Start-Process .\my-report\index.html
```

把 examples\kernels.c 換成你的 C 或 C++ 原始檔。若 Python 指令名稱不同，可以把環境變數 ACCELSCOPE_PYTHON 指向 python.exe。若需要其他標頭，請在指令末端加上 -Iinclude 等旗標。

## 如何填寫設定

- n 為每批迭代數，mhz 為預估時脈，link_gbs 與 memory_gbs 為主機和板上有效頻寬，launch_us 為每批啟動延遲。
- 每個候選迴圈需要填寫 lanes（平行通道數）、ii（兩組輸入間隔的時脈週期數）、depth（第一組結果的延遲週期數）。init 產生的 1 是待修改的假設。
- cpu_ns 為 CPU 每次迭代平均耗時，單位為奈秒。例如 100 萬次迭代耗時 2 毫秒，填 2。沒有量測就保留 null。請一併更新 cpu_source。
- 只想重現內建數字時，用 examples\measured.json 取代 my-design.json。範例的 CPU 數據只適用於隨附程式和當次量測環境。
- 報告的「追平 CPU 需約」是端到端損益平衡點。加速器若連資料常駐都較慢，應先檢查排程和板上記憶體，再考慮主機頻寬。

## PYNQ 實機冒煙測試

在 PYNQ-Z2 或 PYNQ-ZU 的 Jupyter 端執行：

```sh
python tools/pynq-board-test.py --output board-test.json
```

腳本載入板卡隨附的 `base.bit`，記錄型號、PYNQ/Python 平台、CPU 次數基準及可辨識 DMA IP 的暫存器狀態。這是上板連線、overlay 載入與處理器基準，不會聲稱已驗證 AccelScope 所產生的自訂位元流或 DMA 資料路徑。

## 範圍

目前一次分析單一檔案中的一般 for 迴圈。工具以語法和資料寬度推估流量，無法保證沒有別名或跨迭代相依性。需要檢查的迴圈不給速度預測。加法器 RTL 是獨立手寫的驗證範例。Z2 和 ZU 已完成 bundled base overlay 的上板 smoke 驗證；示範中的 AccelScope 自訂核心及 DMA 資料路徑尚未完成實體 FPGA 量測，不能用來保證板上效能。
