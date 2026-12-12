package app.kubiq.client.mixin;

import app.kubiq.client.modules.LeafCulling;
import net.minecraft.core.Direction;
import net.minecraft.world.level.block.LeavesBlock;
import net.minecraft.world.level.block.state.BlockState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Leaf culling (see LeafCulling): a leaf side that touches another leaf block is not drawn. */
@Mixin(LeavesBlock.class)
public class LeavesMixin {
	@Inject(method = "skipRendering", at = @At("HEAD"), cancellable = true)
	private void kubiq$cullInnerLeaves(BlockState self, BlockState neighbor, Direction side, CallbackInfoReturnable<Boolean> cir) {
		if (LeafCulling.active() && neighbor.getBlock() instanceof LeavesBlock) cir.setReturnValue(true);
	}
}
