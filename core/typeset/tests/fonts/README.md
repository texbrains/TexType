# Variable font fixture

[Noto Sans SC](https://github.com/google/fonts/tree/a85815a42757630ce188fdad368c2dfc444d4773/ofl/notosanssc) is distributed under the [SIL Open Font License](OFL.txt). This test copy retains the weight axis and two Chinese characters. It lets the layout tests exercise the same shapes on hosts without Chinese fonts.

To reproduce the subset with FontTools 4.63.0, run the following in this directory using the upstream variable font.

```sh
fonttools subset "NotoSansSC[wght].ttf" --unicodes=U+4E2D,U+6587 --name-IDs=0,1,2,3,4,5,6,13,14,16,17,25 --output-file=NotoSansSC-subset.ttf
```
