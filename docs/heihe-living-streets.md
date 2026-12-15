# 黑河冬城 · 街坊與回看

本輪以中央街、郵政街住宅區和有店門的沿街建築為範圍。仍從一名平民的身高、行程和處境去看城市。建築由本作的輪廓和調色表生成，衣物、人物姿勢和風雪由本作程式生成。沒有打包第三方影片、模型、聲音、貼圖或動捕資料。舊地圖、字體及資料標示沿用原專案。

## 玩起來有何不同

- 店面有櫥架、垂簾、門把、雨棚及冰棱。樓上分戶出現不同窗簾、陽台、晾被和管線。屬於樓體的部分與樓一起切開，無雪季節關閉積雪、冰棱與吹雪。
- 可搜索店面的木箱會隨搜索而空，警報會讓遮棚出現，停電時出現燃料桶、熱氣消退。從第 2 天起各家以不同速度增添木料，至第 31 天封頂。日期、警報、供電與各店搜索旗標來自世界存檔。遮棚及停電效果跟當前狀態走，木料和已搜索狀態隨進度保留。小物只作視覺提示，沒有新增可拿的物品或路障。
- 路人有自己的步幅、停步及遲疑時間。相遇稍微避讓，遇警先回看附近同伴、收身，再往原有去處移動。步態由實際位移推進。主角空手接近門牆會抬手扶靠，肘部按手腕目標求解，雙腳分別取樣路面。緊張時會回頭、聳肩、收臂。積雪上的車印隨路面升降，轉彎、停車與路面顛簸帶動整車姿態。風同時牽動衣襬、圍巾、熱氣、地面薄雪和新車轍旁的雪粉。
- **F4** 切換跟拍。**F9** 回看最近最多六秒的單人戶外動作，再按退出。P 定格，左右鍵各跳半秒，滾輪調整距離。手機在「更多」點「回看」，再次點擊退出，沿用雙指縮放。需要至少約三分之一秒的連續紀錄。聯機停用回看。
- 回看僅暫存自己的位置、衣裝和 20 個關節，最多 250 筆。當下街區暫停，其他人物與事件不倒帶。沒有寫入存檔、同步封包或上傳錄影。室內、跳時及傳送會打斷連續紀錄。回看動作保留原鏡頭縮放控制。

## 參考資料與取捨 · 2026-12-15

| 線索 | 授權範圍與實作取捨 |
| --- | --- |
| [使用者提供的 Reel](https://www.facebook.com/reel/1478165750455210) · [Defilade 商店](https://store.steampowered.com/app/5246700/Defilade/) · [影像索引](https://defilade.app/media/) · [開發者實機索引](https://www.youtube.com/watch?v=YfwYuUn_Xjs) | Reel 僅看見部分畫面。參考車後雪煙、路面雙痕及遮擋後仍能看清人物的構圖。開發者影片僅核對公開索引。未取得素材重用權，未提取任何檔案。 |
| [This War of Mine](https://store.steampowered.com/app/282070/This_War_of_Mine/) | 商業作品，僅參考平民如何從住處、食物與寒冷讀出時間，保留本作的黑河地圖與規則。 |
| [黑河老舊小區除雪](https://www.heihe.gov.cn/hhs/c100749/202611/c11_363933.shtml) · [黑河供暖情況](https://www.heihe.gov.cn/hhs/c100749/202502/c11_320804.shtml) · [黑龍江舊區改造意見](https://www.hlj.gov.cn/hlj/c107918/202108/c00_30633821.shtml) | 公開市政資料提及背街、坡道及台階殘冰和老舊管網。據此設計住戶細節和地表反應。管線走向、熱氣位置、木料累積和缺電情節為美術設計，沒有將報導照片或行文收入遊戲。 |
| [人民網黑河街景](https://ent.people.com.cn/n1/2024/0308/c1012-40191289.html) · [俄文《阿穆爾真理報》街區訪記](https://ampravda.ru/2023/04/27/121160.html) | 前者為搜尋摘要，後者為街區訪記。不同時期店面語言的分布有別，保留已有中俄招牌資料。新聞圖文僅供觀察。 |
| [Ubisoft La Forge](https://www.ubisoft.com/en-us/studio/laforge/news/6xXL85Q3bF2vEj76xmnmIu/introducing-learned-motion-matching) · [CMU 動捕索引](https://mocap.cs.cmu.edu/) | 參考足部固定和過渡問題，以已有骨架和雙段手臂解算處理。CMU 只查到索引，沒有下載或重發動捕檔。未採用第三方模型、訓練資料或程式碼。 |
| [GDC 變形雪地](https://gdcvault.com/play/1020177/Deformable-Snow-Rendering-in-Batman) · [Jolt 車輪文件](https://jrouwe.github.io/JoltPhysicsDocs/5.6.0/class_wheel.html) · [GPU Gems 風場](https://developer.nvidia.com/gpugems/gpugems3/part-i-geometry/chapter-6-gpu-generated-procedural-wind-animations-trees) | 技術參考。用帶時間的既有車印、解析阻尼彈簧與共享陣風函數，保留原碰撞和移動規則。沒有引入額外物理引擎、全市位移貼圖或第三方著色器。 |
| [Poly Haven 雪地](https://polyhaven.com/a/snow_floor) · [資產授權](https://polyhaven.com/license) | 資產可依 CC0 再利用，網站內容另有條款。採用本作頂點色和程序化雪面以配合現有比例，沒有引入新貼圖。 |
| [Kenney 商業街套件](https://kenney.nl/assets/city-kit-commercial) · [ambientCG 材質](https://docs.ambientcg.com/license/) | 公開索引列為 CC0，這次未能重核原始套件頁，沒有採用或分發。現成模組也無法直接對應本作不規則樓房輪廓。 |

## 重現

- 執行 `cargo test --release -p sim --lib street -- --nocapture` 檢查 7 個日期的真實序列化往返與群眾恢復。另有手臂長度、回看上限、定格、跳轉、聯機保護及舊紀錄清除測試。
- `northeast --shots <目錄>` 重拍 11 個原機位。`northeast --winter-film <目錄>` 輸出 360 幀原生遊戲渲染及路徑 CSV，每秒 30 幀。環境變數 `NORTHEAST_REVIEW=1` 附加 167 幀回看。
- 單獨設 `NORTHEAST_STREET_DAYS=1` 後執行同一影片命令，在同一時刻、機位輸出六組存檔和讀回後的 PNG。這是直接設置日期、供電、警報和搜索進度的驗收場景，不能推斷玩家自然生存過一個月。
- `NORTHEAST_BENCH_VARIANTS=base` 配合 `northeast --bench <目錄>` 只跑設定中的原始畫質。CSV 檔附加四個渲染排程區間，依序為抽取至排隊、排隊與準備、繪製提交、清理。CPU 和 GPU 資料存在管線延遲。排程等待也會計入區間，單一長幀無法直接證明顯示卡過載。
