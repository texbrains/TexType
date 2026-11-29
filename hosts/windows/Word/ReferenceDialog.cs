using System;
using System.Collections.Generic;
using System.Drawing;
using System.Windows.Forms;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The numbered equations of the document, in order (number, and the equation's text or "MathType"), the last one
/// before the caret chosen first (a reference usually points back); Enter, a double-click or 插入 chooses one. Modal
/// over Word's window.
/// </summary>
internal sealed class ReferenceDialog : Form
{
    private readonly ListView list = new()
    {
        View = View.Details,
        FullRowSelect = true,
        MultiSelect = false,
        HideSelection = false,
        Dock = DockStyle.Fill,
    };

    private ReferenceDialog(IReadOnlyList<ReferenceTarget> targets, int preselected)
    {
        Text = Texts.InsertReferenceTitle;
        StartPosition = FormStartPosition.CenterParent;
        FormBorderStyle = FormBorderStyle.SizableToolWindow;
        MinimizeBox = MaximizeBox = false;
        ShowInTaskbar = false;
        ClientSize = new Size(420, 320);
        Font = new Font(SystemFonts.MessageBoxFont.FontFamily, 10f);
        list.Columns.Add(Texts.NumberColumn, 90);
        list.Columns.Add(Texts.EquationColumn, 300);
        foreach (var target in targets) list.Items.Add(new ListViewItem([target.Number, target.Preview]));
        if (list.Items.Count > 0)
        {
            var item = list.Items[Math.Max(0, Math.Min(preselected, list.Items.Count - 1))];
            item.Selected = item.Focused = true;
            item.EnsureVisible();
        }
        list.DoubleClick += (_, _) => Choose();

        var insert = new Button { Text = Texts.InsertButton, AutoSize = true };
        var cancel = new Button { Text = Texts.CancelButton, AutoSize = true, DialogResult = DialogResult.Cancel };
        insert.Click += (_, _) => Choose();
        var buttons = new FlowLayoutPanel { Dock = DockStyle.Bottom, FlowDirection = FlowDirection.RightToLeft, AutoSize = true, Padding = new Padding(6) };
        buttons.Controls.Add(cancel);
        buttons.Controls.Add(insert);
        Controls.Add(list);
        Controls.Add(buttons);
        AcceptButton = insert;
        CancelButton = cancel;
    }

    public int Chosen { get; private set; } = -1;

    private void Choose()
    {
        if (list.SelectedIndices.Count == 0) return;
        Chosen = list.SelectedIndices[0];
        DialogResult = DialogResult.OK;
        Close();
    }

    /// <summary>The index of the chosen target, or -1.</summary>
    public static int Show(IWin32Window? owner, IReadOnlyList<ReferenceTarget> targets, int preselected)
    {
        using var dialog = new ReferenceDialog(targets, preselected);
        return dialog.ShowDialog(owner) == DialogResult.OK ? dialog.Chosen : -1;
    }
}
