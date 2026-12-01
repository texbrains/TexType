using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;

namespace TexType.PowerPoint;

/// <summary>
/// A shape replaced by a new one (an edited MathType object, a formula converted into another kind): the new shape
/// takes the old one's place in the stacking order, its title, alternative text, visibility, tags, click and hover
/// actions, animations (main and trigger sequences) and the connectors attached to it, then the old one is deleted.
/// Pointing an existing effect at another shape does not survive deleting the old shape, so the effects are copied with
/// PowerPoint's Animation Painter and each copy moved next to its original; an effect run from a trigger is made again
/// in its sequence. When something fails before the old shape is deleted, what was moved is moved back.
/// </summary>
internal static class ShapeReplacement
{
    public static void Replace(Slide slide, Shape source, Shape target)
    {
        target.Title = source.Title;
        target.AlternativeText = source.AlternativeText;
        try { target.Visible = source.Visible; }
        catch (COMException) { /* PowerPoint keeps the new shape visible */ }
        CopyTags(source, target);
        CopyActions(source, target);
        Order(slide, source, target);
        using var references = new Transfer();
        MoveAnimations(slide, source, target, references);
        MoveConnectors(slide, source, target, references);
        source.Delete();
        references.Commit();
    }

    private static void CopyTags(Shape source, Shape target)
    {
        var (from, to) = (source.Tags, target.Tags);
        try
        {
            for (var index = 1; index <= from.Count; index++) to.Add(from.Name(index), from.Value(index));
        }
        finally
        {
            ComObjects.Release(to);
            ComObjects.Release(from);
        }
    }

    private static void CopyActions(Shape source, Shape target)
    {
        var (from, to) = (source.ActionSettings, target.ActionSettings);
        try
        {
            foreach (var kind in new[] { PpMouseActivation.ppMouseClick, PpMouseActivation.ppMouseOver })
            {
                var (action, copy) = (from[kind], to[kind]);
                try
                {
                    if (action.Action == PpActionType.ppActionNone) continue;
                    copy.Action = action.Action;
                    copy.AnimateAction = action.AnimateAction;
                    if (action.Action is PpActionType.ppActionRunMacro or PpActionType.ppActionRunProgram) copy.Run = action.Run;
                    else if (action.Action == PpActionType.ppActionNamedSlideShow) copy.SlideShowName = action.SlideShowName;
                    else if (action.Action == PpActionType.ppActionHyperlink)
                    {
                        copy.Hyperlink.Address = action.Hyperlink.Address;
                        copy.Hyperlink.SubAddress = action.Hyperlink.SubAddress;
                    }
                }
                finally
                {
                    ComObjects.Release(copy);
                    ComObjects.Release(action);
                }
            }
        }
        finally
        {
            ComObjects.Release(to);
            ComObjects.Release(from);
        }
    }

    // The new shape right above the old one in the stacking order (moved back one step at a time: PowerPoint has no
    // "set the position" for a shape).
    private static void Order(Slide slide, Shape source, Shape target)
    {
        var wanted = source.ZOrderPosition + 1;
        for (var steps = 0; target.ZOrderPosition > wanted && steps < 10000; steps++)
            target.ZOrder(MsoZOrderCmd.msoSendBackward);
    }

    private static void MoveAnimations(Slide slide, Shape source, Shape target, Transfer transfer)
    {
        var timeline = slide.TimeLine;
        var main = timeline.MainSequence;
        var interactive = timeline.InteractiveSequences;
        transfer.Own(timeline, main, interactive);
        int sourceId = source.Id, targetId = target.Id;
        var mainOriginals = Positions(main, sourceId).Count;
        var triggered = new List<(int Sequence, int Position)>();
        for (var index = 1; index <= interactive.Count; index++)
        {
            var sequence = interactive[index];
            try { foreach (var position in Positions(sequence, sourceId)) triggered.Add((index, position)); }
            finally { ComObjects.Release(sequence); }
        }
        if (mainOriginals + triggered.Count > 0)
        {
            source.PickupAnimation();
            target.ApplyAnimation();
            var copies = new List<Effect>();
            for (var index = 1; index <= main.Count; index++)
            {
                var effect = main[index];
                if (Animated(effect) == targetId)
                {
                    copies.Add(effect);
                    transfer.Own(effect);
                    transfer.Undo(() => effect.Delete());
                }
                else
                {
                    ComObjects.Release(effect);
                }
            }
            if (copies.Count != mainOriginals + triggered.Count) throw new InvalidOperationException(Texts.AnimationsNotCopied);
            // the k-th copy right after the k-th original
            for (var k = 0; k < mainOriginals; k++) copies[k].MoveTo(Positions(main, sourceId)[k] + 1);
            for (var j = 0; j < triggered.Count; j++)
            {
                var (index, position) = triggered[j];
                var sequence = interactive[index];
                var original = sequence[position];
                var timing = original.Timing;
                var trigger = timing.TriggerShape;
                transfer.Own(sequence, original, timing, trigger);
                var made = sequence.AddTriggerEffect(target, original.EffectType, timing.TriggerType, trigger);
                transfer.Own(made);
                transfer.Undo(() => made.Delete());
                var madeTiming = made.Timing;
                transfer.Own(madeTiming);
                Try(() => made.Exit = original.Exit);
                Try(() => madeTiming.Duration = timing.Duration);
                Try(() => madeTiming.TriggerDelayTime = timing.TriggerDelayTime);
                Try(() => madeTiming.RepeatCount = timing.RepeatCount);
                Try(() => madeTiming.RewindAtEnd = timing.RewindAtEnd);
                Try(() => made.MoveTo(position + 1));
                copies[mainOriginals + j].Delete();
            }
        }
        // effects the old shape triggers (a click on it runs them)
        for (var index = 1; index <= interactive.Count; index++)
        {
            var sequence = interactive[index];
            transfer.Own(sequence);
            for (var position = 1; position <= sequence.Count; position++)
            {
                var effect = sequence[position];
                var timing = effect.Timing;
                transfer.Own(effect, timing);
                Shape? trigger = null;
                try { trigger = timing.TriggerShape; }
                catch (COMException) { continue; }
                try
                {
                    if (trigger?.Id != sourceId) continue;
                    timing.TriggerShape = target;
                    transfer.Undo(() => timing.TriggerShape = source);
                }
                finally
                {
                    ComObjects.Release(trigger);
                }
            }
        }
    }

    private static void MoveConnectors(Slide slide, Shape source, Shape target, Transfer transfer)
    {
        var shapes = slide.Shapes;
        try
        {
            for (var index = 1; index <= shapes.Count; index++)
            {
                var shape = shapes[index];
                try
                {
                    if (shape.Connector != MsoTriState.msoTrue) continue;
                    var connector = shape.ConnectorFormat;
                    transfer.Own(connector);
                    if (connector.BeginConnected == MsoTriState.msoTrue && Same(connector.BeginConnectedShape, source))
                    {
                        var site = connector.BeginConnectionSite;
                        connector.BeginConnect(target, site);
                        transfer.Undo(() => connector.BeginConnect(source, site));
                    }
                    if (connector.EndConnected == MsoTriState.msoTrue && Same(connector.EndConnectedShape, source))
                    {
                        var site = connector.EndConnectionSite;
                        connector.EndConnect(target, site);
                        transfer.Undo(() => connector.EndConnect(source, site));
                    }
                }
                finally
                {
                    ComObjects.Release(shape);
                }
            }
        }
        finally
        {
            ComObjects.Release(shapes);
        }
    }

    private static bool Same(Shape connected, Shape shape)
    {
        try { return connected.Id == shape.Id; }
        finally { ComObjects.Release(connected); }
    }

    private static List<int> Positions(Sequence sequence, int shapeId)
    {
        var positions = new List<int>();
        for (var index = 1; index <= sequence.Count; index++)
        {
            var effect = sequence[index];
            try { if (Animated(effect) == shapeId) positions.Add(index); }
            finally { ComObjects.Release(effect); }
        }
        return positions;
    }

    private static int Animated(Effect effect)
    {
        Shape? shape = null;
        try
        {
            shape = effect.Shape;
            return shape.Id;
        }
        catch (COMException)
        {
            return 0;
        }
        finally
        {
            ComObjects.Release(shape);
        }
    }

    private static void Try(Action set)
    {
        try { set(); }
        catch (COMException) { /* a setting the effect does not have */ }
    }

    // What was moved, moved back unless committed; the COM objects held for that released at the end.
    private sealed class Transfer : IDisposable
    {
        private readonly Stack<Action> undo = new();
        private readonly List<object?> owned = [];

        public void Undo(Action action) => undo.Push(action);

        public void Own(params object?[] objects) => owned.AddRange(objects);

        public void Commit() => undo.Clear();

        public void Dispose()
        {
            while (undo.Count > 0)
            {
                try { undo.Pop()(); }
                catch (COMException) { /* the undo entry takes it back */ }
            }
            for (var index = owned.Count - 1; index >= 0; index--) ComObjects.Release(owned[index]);
            owned.Clear();
        }
    }
}
