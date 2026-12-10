# Art Direction · 像素美术

## 致谢 Credit

本项目的像素视觉语言采用 **The Human Box**（github.com/1homsi/thehumanbox，MIT © 1homsi）的设计语言。本项目不包含其任何资产文件——我们遵循的是它的视觉语法：

- 暗木 / 黄铜 / 金 的器物面板色阶
- 单一光源来自**左上**
- 四角切口（notch）的面板轮廓
- 粗像素台阶（chunky pixel steps）边框与内嵌
- 等宽像素字体、无抗锯齿渲染
- 「博物馆器物盒」的界面隐喻：世界是盒中之物，面板是黄铜镶嵌的木框

## Design Tokens（apps/web/src/index.css）

```
--px-ink     #14100b   最深底色（页面）
--px-ink-2   #1d1712   内嵌槽位
--px-wood    #2e2318   木面板基色
--px-wood-2  #3a2c1e   木面板渐变中段
--px-grain   #241b12   木纹暗部
--px-brass   #b08d57   黄铜（选中态/滚动条）
--px-brass-2 #8a6b3f   黄铜暗部（描边）
--px-gold    #e8c56a   金（数值/高亮）
--px-gold-2  #f6e3a1   亮金
--px-paper   #e8dcc0   纸墨文字色
--px-red-2   #e8796a   危险/战争/负奖励
--px-green-2 #a4c46a   健康/正奖励
--px-blue-2  #86b4d8   水/启迪
--px-purple-2 #b094d8  瘟疫/超有机体
```

## 像素铬（chrome）配方

每个面板 = 木渐变背景 + 三层描边（ink → brass-2 → ink）+ 左上内高光/右下内阴影 + 4-6px 投影。
按钮按下 = 位移 (1,2) + 内阴影翻转（左上光源下的真实按压）。
数值读数 = ink-2 内嵌槽 + 金色等宽数字。
字体：Silkscreen（拉丁像素）→ Courier New → ui-monospace → Noto Sans SC（中文回退）。

## 世界地图

- 320×180 像素世界，Canvas2D `image-rendering: pixelated` 最近邻缩放。
- 12 群系调色 + 相邻异质群系的 rim light 像素（左上光源在地图上同样成立）。
- 居民 = 单像素点亮，部落染色；聚落 = 黄铜小屋；部落 = 旗帜像素。
- 13 个可切换图层（地形/食物/水/居民/部落/聚落/文明疆域/语言丰富度/奖励场/社会网络/战争/瘟疫/神迹）。

## 图标

全部为 5×5 像素网格，以 CSS box-shadow 绘制（`ui/PixelIcon.tsx`），零图片资产。
