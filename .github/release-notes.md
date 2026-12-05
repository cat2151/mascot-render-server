$name v$version (Windows x64)

## 配布物
- `$name-$version-windows-x64.zip`: `psd-viewer-tui.exe`、`mascot-render-server.exe`、`mascot-render-status-tui.exe`、`LICENSE`。VC++ ランタイムを静的リンクしているので、Microsoft Visual C++ 再頒布可能パッケージは不要
- 3つの exe は同じフォルダに置いたまま使う（`psd-viewer-tui.exe` が同じフォルダの `mascot-render-server.exe` を起動する）

## この版について
- GitHub Actions が毎日自動でビルドし、公開している（commit が変わらない日は作り直さない）
- 通っているのは自動の検査（ビルド、VC++ ランタイムのリンク検査、テスト）だけで、人による動作確認はしていない

<details>
<summary>ビルドに使った commit</summary>

- mascot-render-server: $commit

</details>

$build_inputs
