using System;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// An equation number format of the user's own, in MathType's notation (<see cref="NumberPattern"/>): the format, the
/// chapter, section and equation numbers put in at the caret, each as 1, I, i, A or a, and two numbers as they will look,
/// or why the format cannot be used. Modal over Word's window.
/// </summary>
internal sealed class NumberFormatDialog : Form
{
    // MathType splits a longer document property over several
    private const int MaxLength = 255;

    private readonly TextBox format = new() { Width = 300, MaxLength = MaxLength, Margin = new Padding(3, 3, 3, 9) };
    // two lines, for the longest reason
    private readonly Label state = new() { AutoSize = false, Size = new Size(300, 40), Margin = new Padding(3, 9, 3, 9) };
    private readonly Button ok = new() { Text = Texts.OkButton, AutoSize = true, DialogResult = DialogResult.OK };

    private NumberFormatDialog(string title, NumberPattern current)
    {
        SuspendLayout();
        Text = title;
        StartPosition = FormStartPosition.CenterParent;
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MinimizeBox = MaximizeBox = false;
        ShowInTaskbar = false;
        AutoSize = true;
        AutoSizeMode = AutoSizeMode.GrowAndShrink;
        Font = new Font(SystemFonts.MessageBoxFont.FontFamily, 10f);

        var counters = new FlowLayoutPanel { AutoSize = true, Margin = Padding.Empty };
        counters.Controls.AddRange(
        [
            CounterButton(Texts.ChapterCounter, 'C'), CounterButton(Texts.SectionCounter, 'S'), CounterButton(Texts.EquationCounter, 'E'),
        ]);
        var cancel = new Button { Text = Texts.CancelButton, AutoSize = true, DialogResult = DialogResult.Cancel };
        var buttons = new FlowLayoutPanel { AutoSize = true, FlowDirection = FlowDirection.RightToLeft, Anchor = AnchorStyles.Right, Margin = Padding.Empty };
        buttons.Controls.AddRange([cancel, ok]);
        var rows = new TableLayoutPanel { AutoSize = true, ColumnCount = 1, Padding = new Padding(9) };
        rows.Controls.AddRange([format, counters, state, buttons]);
        Controls.Add(rows);
        AcceptButton = ok;
        CancelButton = cancel;
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        ResumeLayout(true);

        format.TextChanged += (_, _) => ShowState();
        format.Text = current.Text;
        format.SelectionStart = format.TextLength;
    }

    // Puts a counter in at the caret (over the selection), in the style chosen from its menu.
    private Button CounterButton(string text, char counter)
    {
        var styles = new ContextMenuStrip { ShowImageMargin = false };
        foreach (var style in "1IiAa")
        {
            var number = NumberPattern.Of($"#E{style}")!;
            var sample = string.Join(", ", Enumerable.Range(1, 3).Select(value => number.Format(0, 0, value)));
            styles.Items.Add(sample, null, (_, _) =>
            {
                format.SelectedText = $"#{counter}{style}";
                format.Focus();
            });
        }
        var button = new Button { Text = $"{text} ▾", AutoSize = true };
        button.Click += (_, _) => styles.Show(button, 0, button.Height);
        button.Disposed += (_, _) => styles.Dispose();
        return button;
    }

    private void ShowState()
    {
        var problem = NumberPattern.Problem(format.Text);
        ok.Enabled = problem is null;
        state.ForeColor = problem is null ? SystemColors.ControlText : Color.Firebrick;
        state.Text = problem ?? Preview(NumberPattern.Of(format.Text)!);
    }

    private static string Preview(NumberPattern format) => Texts.NumberPreview(format.Format(1, 1, 1), format.Format(2, 3, 12));

    /// <summary>The format the user entered, starting from <paramref name="current"/>; null when the user cancelled.</summary>
    public static NumberPattern? Ask(IWin32Window? owner, string title, NumberPattern current)
    {
        using var dialog = new NumberFormatDialog(title, current);
        return dialog.ShowDialog(owner) == DialogResult.OK ? NumberPattern.Of(dialog.format.Text) : null;
    }
}
